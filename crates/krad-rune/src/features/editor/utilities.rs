use super::{lens, Model, Problem, UtilityTab};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::extension_view::shape,
    runtime::extensions::DockItem,
    ui::plain_text::plain_title,
    ui::widgets::{
        c, clipped_panel as panel, dot, hair, heading, label, mono, strip, ACTIVE, BODY, GOLD,
        MUTED, SUB, WHITE,
    },
    State,
};
use rune::{col, El, FocusGroupAxis, ScrollSpec};
const PROBLEM_HEIGHT: f32 = 44.;
const TAB_HEIGHT: f32 = 28.;
pub(crate) const CHAT_PANEL: &str = "editor-chat";
const CHAT_HEADER: f32 = 44.;

const TABS_LABEL: &str = "Utilities";
const PROBLEMS_LIST: &str = "Problems list";
const ACTIVITY_LOG: &str = "Recent activity";
const TERMINAL_KEY: &str = "editor-util-terminal";
const PROBLEMS_KEY: &str = "editor-util-problems";
const ACTIVITY_KEY: &str = "editor-util-activity";
const EXTENSION_KEY: &str = "editor-util-extension";
const EXTENSION_BODY: &str = "editor-util-body-extension";
const TERMINAL_BODY: &str = "editor-util-body-terminal";
const PROBLEMS_BODY: &str = "editor-util-body-problems";
const ACTIVITY_BODY: &str = "editor-util-body-activity";

impl UtilityTab {
    const ALL: [Self; 3] = [Self::Terminal, Self::Problems, Self::Activity];

    fn key(self) -> &'static str {
        match self {
            Self::Terminal => TERMINAL_KEY,
            Self::Problems => PROBLEMS_KEY,
            Self::Activity => ACTIVITY_KEY,
            Self::Extension => EXTENSION_KEY,
        }
    }

    fn body(self) -> &'static str {
        match self {
            Self::Terminal => TERMINAL_BODY,
            Self::Problems => PROBLEMS_BODY,
            Self::Activity => ACTIVITY_BODY,
            Self::Extension => EXTENSION_BODY,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::Problems => "Problems",
            Self::Activity => "Activity",
            Self::Extension => "Extension",
        }
    }
}

impl Model {
    pub(crate) fn shows_utility(&self, tab: UtilityTab) -> bool {
        !self.panel_hidden && self.utility_tab == tab
    }
}

fn problems_label(count: usize) -> String {
    match count {
        1 => "1 problem".into(),
        _ => format!("{count} problems"),
    }
}

fn tab_button(m: &Model, target: UtilityTab, compact: bool) -> El {
    let active = m.utility_tab == target;
    let title = target.title();
    let mut tab = col()
        .key(target.key())
        .label(title)
        .help(title)
        .role("tab")
        .checked(active)
        .focusable(true)
        .hover_fill(hair())
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            s.home.editor.set_utility_tab(target);
            if target == UtilityTab::Terminal {
                s.home.open_editor_terminal(tx);
            }
        });
    if active {
        tab = tab.controls(target.body());
    }
    let tone = if active { WHITE } else { SUB };
    let mut content = strip(5.).px(6.).h(TAB_HEIGHT).child(if compact {
        let path = match target {
            UtilityTab::Terminal => Mark::new(Glyph::Command, "M2 3H14V13H2ZM5 6L7 8L5 10M9 10H11"),
            UtilityTab::Problems => Mark::new(Glyph::Warning, "M8 2L15 14H1ZM8 6V9M8 11V11.5"),
            UtilityTab::Activity | UtilityTab::Extension => {
                Mark::new(Glyph::Pulse, "M1 8H5L7 3L10 13L12 8H15")
            }
        };
        crate::ui::tokens::icon(path, 16., tone)
    } else {
        label(title, 12., tone)
    });
    if target == UtilityTab::Problems {
        let count = m.problems.len();
        tab = tab.description(problems_label(count));
        if count > 0 {
            content = content.child(
                label(&count.to_string(), 11., GOLD)
                    .px(4.)
                    .radius(6.)
                    .fill(c(ACTIVE)),
            );
        }
    }
    let underline = rune::el().h(1.5).w_full();
    tab.child(content).child(if active {
        underline.fill(c(WHITE))
    } else {
        underline
    })
}

fn extension_tab(m: &Model, item: &DockItem, compact: bool) -> El {
    let is_active = m.utility_tab == UtilityTab::Extension && item.is_shown;
    let tone = if is_active { WHITE } else { SUB };
    let title = plain_title(&item.title);
    let (extension, view) = (item.extension.clone(), item.view.clone());
    let content = strip(5.).px(6.).h(TAB_HEIGHT).child(if compact {
        rune::icon(shape(item.icon), 16.).color(c(tone))
    } else {
        label(&title, 12., tone)
    });
    let underline = rune::el().h(1.5).w_full();
    col()
        .key(extension_tab_key(item))
        .label(title.clone())
        .help(title)
        .role("tab")
        .checked(is_active)
        .focusable(true)
        .hover_fill(hair())
        .on_press(move |s: &mut State| s.home.press_extension_item(&extension, &view))
        .child(content)
        .child(if is_active {
            underline.fill(c(WHITE))
        } else {
            underline
        })
}

fn extension_tab_key(item: &DockItem) -> String {
    format!("{EXTENSION_KEY}-{}-{}", item.extension, item.view)
}

fn tabs(m: &Model, compact: bool) -> El {
    let shown = m.extension_tabs.iter().find(|item| item.is_shown);
    let active = shown
        .filter(|_| m.utility_tab == UtilityTab::Extension)
        .map_or_else(|| m.utility_tab.key().to_owned(), extension_tab_key);
    let list = UtilityTab::ALL.into_iter().fold(
        strip(2.)
            .key("editor-util-tabs")
            .label(TABS_LABEL)
            .role("tablist")
            .focus_group()
            .focus_group_axis(FocusGroupAxis::Horizontal)
            .no_focus_follows()
            .focus_group_active(active),
        |list, target| list.child(tab_button(m, target, compact)),
    );
    let items = m.extension_tabs.iter();
    list.children(items.map(|item| extension_tab(m, item, compact)))
}

fn tab_panel(tab: UtilityTab) -> El {
    col()
        .key(tab.body())
        .role("tabpanel")
        .labelled_by(tab.key())
        .grow(1.)
        .min_h(0.)
}

pub(crate) struct TerminalBody {
    pub(crate) main: El,
    pub(crate) split: Option<El>,
}

impl From<El> for TerminalBody {
    fn from(main: El) -> Self {
        Self { main, split: None }
    }
}

impl TerminalBody {
    fn view(self, m: &Model, width: f32) -> El {
        use crate::ui::split::{divider, Axis};
        let Some(second) = self.split else {
            return self.main;
        };
        let available = (width - 8.).max(0.);
        let min = 140_f32.min(available * 0.3);
        let max = available - min;
        let left = m.terminal_width.value(available * 0.5, min, max);
        rune::row()
            .grow(1.)
            .min_h(0.)
            .w_full()
            .child(
                col()
                    .key("editor-primary-terminal")
                    .w(left)
                    .h_full()
                    .child(self.main),
            )
            .child(
                divider("Resize terminals", Axis::Left, left, min, max, |s| {
                    &mut s.home.editor.terminal_width
                })
                .center()
                .child(
                    rune::el()
                        .w(1.)
                        .h_full()
                        .fill(crate::ui::theme::wash().alpha(0.14)),
                ),
            )
            .child(col().min_w(0.).grow(1.).h_full().child(second))
    }
}

fn terminal_body(terminal: Option<El>) -> El {
    let body = tab_panel(UtilityTab::Terminal).min_w(0.);
    match terminal {
        Some(live) => body.child(live),
        None => {
            body.px(16.)
                .py(4.)
                .child(label("Terminal unavailable in this workspace", 12.5, MUTED))
        }
    }
}

fn problem_row(m: &Model, index: usize, problem: &Problem) -> El {
    let tone = lens::tone(problem.severity);
    let mut text = col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(label(&problem.message, 12.5, BODY).w_full().truncate());
    let mut item = strip(6.)
        .key(format!("editor-problem-{index}"))
        .h(PROBLEM_HEIGHT)
        .px(4.)
        .radius(6.)
        .child(dot(tone));
    if let Some(path) = &problem.path {
        let location = match problem.line {
            Some(line) => format!("{}:{line}", path.display()),
            None => path.display().to_string(),
        };
        text = text.child(mono(&location, 11., MUTED).w_full().truncate());
        let target = path.clone();
        let line = problem.line;
        item = item
            .label(format!("{}, {location}", problem.message))
            .role("button")
            .focusable(true)
            .hover_fill(hair())
            .on_press(move |s: &mut State| {
                s.home.editor.open_at(target.clone(), line, &s.home.drafts);
            });
    }
    item = item.child(text);
    if !m.language.fixable(problem) {
        return item;
    }
    strip(4.)
        .key(format!("editor-problem-row-{index}"))
        .child(item.grow(1.).min_w(0.))
        .child(quick_fix::ask_button(index, problem))
}

fn problems_body(m: &Model) -> El {
    let panel = tab_panel(UtilityTab::Problems);
    if let Some(fixing) = quick_fix::panel(m) {
        return panel.child(fixing);
    }
    let problems = &m.problems;
    if problems.is_empty() {
        return panel.child(label("No problems reported", 12.5, MUTED).px(16.).py(8.));
    }
    let list = col()
        .key("editor-problems-list")
        .label(PROBLEMS_LIST)
        .role("list")
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Vertical)
        .focus_group_memory(true)
        .grow(1.)
        .min_h(0.)
        .px(8.)
        .py(4.)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("editor-problem-rows")
                .w_full()
                .gap(2.)
                .growth(rune::GrowthSpec::default())
                .virtual_rows_version(problems.len())
                .virtual_rows(
                    problems.len(),
                    PROBLEM_HEIGHT,
                    |_: &State, index| format!("diagnostic-{index}").into(),
                    |s: &State, index| {
                        let editor = &s.home.editor;
                        editor.problems.get(index).map_or_else(rune::el, |problem| {
                            col().w_full().child(problem_row(editor, index, problem))
                        })
                    },
                ),
        );
    panel.child(list)
}

fn activity_body(activity: &[String]) -> El {
    let panel = tab_panel(UtilityTab::Activity);
    if activity.is_empty() {
        return panel.child(label("No recent activity", 12.5, MUTED).px(16.).py(8.));
    }
    let log = activity.iter().enumerate().fold(
        col()
            .key("editor-activity-log")
            .label(ACTIVITY_LOG)
            .role("log")
            .grow(1.)
            .min_h(0.)
            .px(16.)
            .py(4.)
            .gap(4.)
            .scroll(ScrollSpec::default()),
        |log, (index, entry)| {
            log.child(
                mono(entry, 12.5, SUB)
                    .key(format!("editor-activity-{index}"))
                    .wrap(),
            )
        },
    );
    panel.child(log)
}

pub(crate) fn open_terminal_button() -> El {
    crate::ui::tokens::button("Open terminal")
        .key("add-terminal")
        .help("Open terminal")
        .press_on_return()
        .size(26., 26.)
        .child(crate::ui::tokens::icon(
            Mark::new(Glyph::Add, "M8 2V14M2 8H14"),
            16.,
            SUB,
        ))
        .on_press(|s: &mut State, tx: &mut rune::Tx| {
            s.home.editor.set_utility_tab(UtilityTab::Terminal);
            s.home.new_editor_terminal(tx);
        })
}

pub(super) fn drawer(
    m: &Model,
    terminal: Option<TerminalBody>,
    activity: &[String],
    width: f32,
    height: f32,
    terminal_actions: Option<El>,
) -> El {
    let mut header = strip(4.)
        .key("editor-utilities-header")
        .px(10.)
        .h(36.)
        .child(tabs(m, width < 370. || m.problems.len() >= 1000));
    if let Some(actions) = terminal_actions {
        header = header.child(crate::ui::widgets::space()).child(actions);
    }
    let body = match m.utility_tab {
        UtilityTab::Terminal => terminal_body(terminal.map(|panel| panel.view(m, width))),
        UtilityTab::Problems => problems_body(m),
        UtilityTab::Activity => activity_body(activity),
        UtilityTab::Extension => {
            tab_panel(UtilityTab::Extension).children(terminal.map(|shown| shown.main))
        }
    };
    panel()
        .key("editor-utilities")
        .h(height)
        .child(header)
        .child(body)
}

pub(super) fn chat_panel(m: &Model, chat: El, width: f32) -> El {
    let mut header = strip(8.)
        .key("editor-chat-header")
        .role("button")
        .focusable(true)
        .press_on_return()
        .label("Switch session or chat")
        .help("Switch session or chat")
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.home.choose_editor_chat(tx))
        .grow(1.)
        .min_w(0.)
        .h(30.)
        .px(8.)
        .radius(6.)
        .child(heading("Chat", 13.));
    if let Some(subtitle) = &m.chat_subtitle {
        header = header.child(
            label(subtitle, 13., MUTED)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        );
    }
    header = header.child(crate::ui::tokens::icon(
        Mark::new(Glyph::ChevronDown, "M4 6l4 4 4-4"),
        14.,
        MUTED,
    ));
    let mut bar = strip(2.).h(CHAT_HEADER).px(8.).child(header);
    if m.chat_target.is_some() {
        bar = bar
            .child(
                crate::ui::tokens::button("New chat in this session")
                    .key("editor-chat-new")
                    .help("New chat in this session")
                    .size(28., 28.)
                    .press_on_return()
                    .child(crate::ui::tokens::icon(
                        Mark::new(Glyph::Add, "M8 2V14M2 8H14"),
                        16.,
                        SUB,
                    ))
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.home.add_editor_chat(None, tx)),
            )
            .child(
                crate::ui::tokens::button("New chat with agent")
                    .key("editor-chat-agents")
                    .size(20., 28.)
                    .help("New chat with agent")
                    .press_on_return()
                    .child(crate::ui::tokens::icon(
                        Mark::new(Glyph::ChevronDown, "M4 6l4 4 4-4"),
                        14.,
                        SUB,
                    ))
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.home.choose_editor_agent(tx)),
            );
    }
    panel().key(CHAT_PANEL).w(width).child(bar).child(
        col()
            .key("editor-chat-body")
            .grow(1.)
            .min_h(0.)
            .min_w(0.)
            .child(chat),
    )
}

mod quick_fix;
#[cfg(test)]
mod tests;
