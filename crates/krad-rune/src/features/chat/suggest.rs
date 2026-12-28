use super::{label, mono, Seat, SURFACE};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::bridge::Bridge,
    ui::tokens::{icon, ink, DIM, FG, SOFT},
    ui::Load,
    State,
};
use krad_domain::{
    search_skills, shared_skill_message, AgentPreset, CommandOffer, EntryKind, EnvironmentName,
    IndexEntry, Skill, SkillSettings, SkillSource,
};
use krad_protocol::{Answer, ChatCommand, Command, RepoAsk, RepoCommand};
use rune::{col, row, Color, El, Key, KeyEvent, Mods, ScrollSpec, Shadow, TextEdit, Tx};
use std::{borrow::Cow, ops::Range, path::PathBuf};

const MENTION: char = '@';
const COMMAND: char = '/';
const LIMIT: usize = 50;
const ROW_HEIGHT: f32 = 32.;
const VISIBLE_ROWS: f32 = 8.;
const PADDING: f32 = 5.;
const GAP: f32 = 8.;
const MENU: &str = "chat-suggestions";
const FILE: Mark = Mark::new(Glyph::File, "M4 2H9L12 5V14H4ZM9 2V5H12");
const FOLDER: Mark = Mark::new(Glyph::Folder, "M2 4H6L8 6H14V13H2Z");
const SLASH: Mark = Mark::new(Glyph::Slash, "M10 3L6 13");
const NO_FILES: &str = "No files match";
const NO_COMMANDS: &str = "No commands or skills match";
const LOADING: &str = "Searching…";

pub(crate) type Place = (String, PathBuf);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Chat(Seat),
    NewChat,
}

impl Surface {
    fn parts(self, s: &mut State) -> (&mut Suggest, &mut TextEdit) {
        match self {
            Self::Chat(seat) => {
                let chat = seat.chat_mut(s);
                (&mut chat.suggest, &mut chat.draft)
            }
            Self::NewChat => (&mut s.home.start_chat.suggest, &mut s.home.start_chat.draft),
        }
    }

    fn draft(self) -> Cow<'static, str> {
        match self {
            Self::Chat(seat) => seat.key(super::DRAFT),
            Self::NewChat => Cow::Borrowed(super::start::DRAFT),
        }
    }

    fn anchor(self) -> Cow<'static, str> {
        match self {
            Self::Chat(seat) => seat.key("chat-composer"),
            Self::NewChat => Cow::Borrowed("new-chat-composer"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Mention,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Trigger {
    kind: Kind,
    range: Range<usize>,
    query: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Entry(IndexEntry),
    Command(Skill),
}

impl Row {
    fn text(&self) -> String {
        match self {
            Self::Command(skill) => format!("{COMMAND}{} ", skill.name),
            Self::Entry(entry) => {
                let path = shown_path(entry);
                if path.contains(char::is_whitespace) {
                    format!("{MENTION}\"{path}\" ")
                } else {
                    format!("{MENTION}{path} ")
                }
            }
        }
    }
}

pub(crate) struct Offers<'a> {
    pub(crate) place: Option<Place>,
    pub(crate) harness: Option<AgentPreset>,
    pub(crate) commands: &'a [CommandOffer],
    pub(crate) settings: SkillSettings,
}

#[derive(Default)]
pub(crate) struct Suggest {
    trigger: Option<Trigger>,
    dismissed: Option<Trigger>,
    selected: usize,
    rows: Vec<Row>,
    files: Load<Vec<IndexEntry>>,
    searched: Option<(Place, String)>,
    skills: Load<Vec<Skill>>,
    known: Vec<Skill>,
    listed: Option<Place>,
}

fn trigger(text: &str, cursor: usize) -> Option<Trigger> {
    let before = text.get(..cursor)?;
    let start = before
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())
        .map_or(0, |(at, ch)| at + ch.len_utf8());
    let word = &before[start..];
    let kind = match word.chars().next()? {
        MENTION => Kind::Mention,
        COMMAND if before[..start].trim().is_empty() => Kind::Command,
        _ => return None,
    };
    Some(Trigger {
        kind,
        range: start..cursor,
        query: word[1..].to_owned(),
    })
}

fn shown_path(entry: &IndexEntry) -> String {
    let path = entry.path.to_string_lossy().replace('\\', "/");
    match entry.kind {
        EntryKind::Directory => format!("{path}/"),
        EntryKind::File => path,
    }
}

fn offered(commands: &[CommandOffer]) -> Vec<Skill> {
    commands
        .iter()
        .map(|command| Skill {
            name: command.name.clone(),
            description: command.description.clone(),
            source: SkillSource::Claude,
        })
        .collect()
}

impl Suggest {
    fn is_open(&self) -> bool {
        self.trigger.is_some() && self.trigger != self.dismissed
    }

    fn is_waiting(&self) -> bool {
        let Some(trigger) = &self.trigger else {
            return false;
        };
        match trigger.kind {
            Kind::Mention => matches!(self.files, Load::Pending(_)),
            Kind::Command => matches!(self.skills, Load::Pending(_)),
        }
    }

    pub(crate) fn sync(
        &mut self,
        draft: &TextEdit,
        offers: &Offers<'_>,
        bridge: &Bridge,
        tx: &mut Tx,
    ) -> bool {
        let found = (draft.anchor == draft.focus)
            .then(|| trigger(&draft.text, draft.focus))
            .flatten();
        let mut changed = found != self.trigger;
        if changed {
            self.selected = 0;
            if found.is_none() {
                self.dismissed = None;
            }
            let opened = found
                .as_ref()
                .is_some_and(|found| self.trigger.as_ref().map(|old| old.kind) != Some(found.kind));
            self.trigger = found;
            if opened && self.wants(Kind::Command) {
                self.list_skills(offers, bridge);
            }
        }
        if self.wants(Kind::Mention) {
            self.search_files(offers, bridge);
        }
        let files = self.files.poll(tx);
        if self.skills.poll(tx) {
            if let Load::Ready(skills) = &mut self.skills {
                self.known = std::mem::take(skills);
            }
            changed = true;
        }
        if changed || files {
            self.rows = self.matching(offers);
            self.selected = self.selected.min(self.rows.len().saturating_sub(1));
        }
        changed || files
    }

    fn wants(&self, kind: Kind) -> bool {
        self.trigger.as_ref().is_some_and(|open| open.kind == kind)
    }

    fn list_skills(&mut self, offers: &Offers<'_>, bridge: &Bridge) {
        let Some((environment, root)) = offers.place.clone() else {
            return;
        };
        if self.listed != offers.place {
            self.known.clear();
            self.listed.clone_from(&offers.place);
        }
        self.skills = bridge.ask(
            Command::Repo(RepoCommand {
                environment: EnvironmentName::new(environment),
                ask: RepoAsk::ChatSkills { root: Some(root) },
            }),
            |answer| match answer {
                Answer::ChatSkills { skills } => Some(skills),
                _ => None,
            },
        );
    }

    fn search_files(&mut self, offers: &Offers<'_>, bridge: &Bridge) {
        let Some((place, open)) = offers.place.clone().zip(self.trigger.as_ref()) else {
            return;
        };
        let wanted = (place, open.query.clone());
        if self.searched.as_ref() == Some(&wanted) {
            return;
        }
        let ((environment, root), query) = wanted.clone();
        self.searched = Some(wanted);
        self.files = bridge.ask(
            Command::Chat(ChatCommand::Mentions {
                environment: EnvironmentName::new(environment),
                root,
                query,
                limit: LIMIT,
            }),
            |answer| match answer {
                Answer::Mentions(found) => Some(found.entries),
                _ => None,
            },
        );
    }

    fn matching(&self, offers: &Offers<'_>) -> Vec<Row> {
        let Some(open) = &self.trigger else {
            return Vec::new();
        };
        match open.kind {
            Kind::Mention => match &self.files {
                Load::Ready(entries) => entries.iter().cloned().map(Row::Entry).collect(),
                Load::Pending(_) => self
                    .rows
                    .iter()
                    .filter(|row| matches!(row, Row::Entry(_)))
                    .cloned()
                    .collect(),
                Load::Idle | Load::Failed(_) => Vec::new(),
            },
            Kind::Command => {
                let shares = offers.harness.is_none_or(AgentPreset::reads_shared_skills);
                let own = offered(offers.commands);
                let known = if shares || own.is_empty() {
                    &self.known
                } else {
                    &own
                };
                search_skills(known, &offers.settings, &open.query, LIMIT)
                    .into_iter()
                    .cloned()
                    .map(Row::Command)
                    .collect()
            }
        }
    }

    fn step(&mut self, down: bool, tx: &mut Tx) {
        let count = self.rows.len();
        if count == 0 {
            return;
        }
        self.selected = if down {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        tx.scroll_into_view(row_key(self.selected));
    }

    pub(crate) fn message(
        &self,
        harness: Option<AgentPreset>,
        settings: &SkillSettings,
        text: String,
    ) -> String {
        if !harness.is_some_and(AgentPreset::reads_shared_skills) {
            return text;
        }
        let file = text
            .trim_start()
            .strip_prefix(COMMAND)
            .and_then(|rest| rest.split_whitespace().next())
            .filter(|name| settings.allows_call(name))
            .and_then(|name| self.known.iter().find(|skill| skill.name == name))
            .and_then(|skill| match &skill.source {
                SkillSource::Shared(file) => Some(file.to_string_lossy().into_owned()),
                SkillSource::Claude => None,
            });
        match file {
            Some(file) => shared_skill_message(&text, &file),
            None => text,
        }
    }
}

fn row_key(index: usize) -> String {
    format!("chat-suggestion-{index}")
}

fn accept(s: &mut State, surface: Surface, index: usize) -> bool {
    let (suggest, draft) = surface.parts(s);
    let Some((open, row)) = suggest.trigger.clone().zip(suggest.rows.get(index)) else {
        return false;
    };
    draft.anchor = open.range.start;
    draft.focus = open.range.end;
    draft.insert(&row.text());
    suggest.trigger = None;
    suggest.rows.clear();
    true
}

pub(super) fn key(s: &mut State, surface: Surface, event: &KeyEvent, tx: &mut Tx) -> bool {
    let (suggest, _) = surface.parts(s);
    if !suggest.is_open() || event.mods != Mods::default() {
        return false;
    }
    match event.key {
        Key::Escape => {
            suggest.dismissed.clone_from(&suggest.trigger);
            true
        }
        Key::Down | Key::Up if !suggest.rows.is_empty() => {
            suggest.step(event.key == Key::Down, tx);
            true
        }
        Key::Enter | Key::Tab => {
            let selected = suggest.selected;
            accept(s, surface, selected)
        }
        _ => false,
    }
}

fn line(row_shown: &Row, index: usize, active: bool, surface: Surface) -> El {
    let (mark, name, detail) = match row_shown {
        Row::Entry(entry) => {
            let name = entry.path.file_name().map_or_else(
                || shown_path(entry),
                |name| name.to_string_lossy().into_owned(),
            );
            let folder = entry
                .path
                .parent()
                .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned());
            let mark = match entry.kind {
                EntryKind::Directory => FOLDER,
                EntryKind::File => FILE,
            };
            (mark, name, folder)
        }
        Row::Command(skill) => (SLASH, skill.name.clone(), skill.description.clone()),
    };
    row()
        .key(row_key(index))
        .label(name.clone())
        .role("option")
        .checked(active)
        .h(ROW_HEIGHT)
        .px(8.)
        .gap(8.)
        .center_y()
        .radius(6.)
        .fill(if active {
            crate::ui::theme::wash().alpha(0.08)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(icon(mark, 14., DIM))
        .child(label(name, 13., if active { FG } else { SOFT }))
        .child(mono(detail, 12., DIM).grow(1.).min_w(0.).truncate())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            accept(s, surface, index);
            tx.focus(surface.draft(), false);
        })
}

pub(super) fn menu(suggest: &Suggest, surface: Surface, width: f32) -> Option<El> {
    if !suggest.is_open() {
        return None;
    }
    let open = suggest.trigger.as_ref()?;
    let mut list = col()
        .role("listbox")
        .max_h(ROW_HEIGHT * VISIBLE_ROWS)
        .scroll(ScrollSpec::default());
    if suggest.rows.is_empty() {
        let note = match (suggest.is_waiting(), open.kind) {
            (true, _) => LOADING,
            (false, Kind::Mention) => NO_FILES,
            (false, Kind::Command) => NO_COMMANDS,
        };
        list = list.child(
            row()
                .h(ROW_HEIGHT)
                .px(8.)
                .center_y()
                .child(label(note, 13., DIM)),
        );
    }
    for (index, item) in suggest.rows.iter().enumerate() {
        list = list.child(line(item, index, index == suggest.selected, surface));
    }
    let menu = col()
        .key(MENU)
        .label(match open.kind {
            Kind::Mention => "Files and folders",
            Kind::Command => "Commands and skills",
        })
        .anchored_fit(surface.anchor(), rune::Side::Top, rune::Align::Start, GAP)
        .w(width)
        .padding(PADDING)
        .radius(10.)
        .fill(ink(SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .hit()
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..Shadow::default()
        })
        .child(list);
    Some(match surface {
        Surface::Chat(Seat::Subagent) => menu,
        Surface::Chat(Seat::Main) | Surface::NewChat => {
            menu.anchored_in(crate::features::editor::CHAT_PANEL)
        }
    })
}

#[cfg(test)]
mod tests;
