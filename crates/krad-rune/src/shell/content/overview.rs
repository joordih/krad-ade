use super::{caption, item};
use crate::{
    runtime::profile::{Environment, Group, Session, SessionFilter},
    shell::Model,
    ui::{
        self,
        theme::{color, wash},
        INK, MUTED, SECONDARY,
    },
    State,
};
use rune::{
    col, el, row, text_input, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextEdit, TextStyle, Tx,
};
use std::{cell::OnceCell, rc::Rc};

const ROWS: &str = "session-overview-rows";
const ROW: f32 = 36.;
const GAP: f32 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Slot {
    Section,
    Session(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GroupRows {
    group: usize,
    start: usize,
    sessions: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Rows {
    All(Rc<[GroupRows]>),
    Found(Rc<[(usize, Slot)]>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Overview {
    rows: Rows,
    pub(super) count: usize,
}

impl Overview {
    pub(super) fn new(
        env: &Environment,
        only: Option<usize>,
        query: &str,
        filter: &SessionFilter,
    ) -> Self {
        let groups = env
            .groups
            .iter()
            .enumerate()
            .filter(|(index, _)| only.is_none_or(|only| only == *index));
        if query.is_empty() {
            Self::all(groups)
        } else {
            Self::found(&filter.find(env, query), only)
        }
    }

    fn all<'a>(groups: impl Iterator<Item = (usize, &'a Group)>) -> Self {
        let mut count = 0;
        let groups = groups
            .filter(|(_, group)| !group.sessions.is_empty())
            .map(|(index, group)| {
                let rows = GroupRows {
                    group: index,
                    start: count,
                    sessions: group.sessions.len(),
                };
                count += group.sessions.len() + 1;
                rows
            })
            .collect();
        Self {
            rows: Rows::All(groups),
            count,
        }
    }

    fn found(matches: &[(usize, usize)], only: Option<usize>) -> Self {
        let mut rows = Vec::new();
        for group in matches.chunk_by(|a, b| a.0 == b.0) {
            let index = group[0].0;
            if only.is_some_and(|wanted| wanted != index) {
                continue;
            }
            rows.push((index, Slot::Section));
            rows.extend(group.iter().map(|&(g, s)| (g, Slot::Session(s))));
        }
        Self {
            count: rows.len(),
            rows: Rows::Found(rows.into()),
        }
    }

    pub(super) fn slot(&self, row: usize) -> Option<(usize, Slot)> {
        match &self.rows {
            Rows::All(groups) => {
                let index = groups
                    .partition_point(|rows| rows.start <= row)
                    .checked_sub(1)?;
                let rows = groups.get(index)?;
                let slot = match row - rows.start {
                    0 => Slot::Section,
                    local if local > rows.sessions => return None,
                    local => Slot::Session(local - 1),
                };
                Some((rows.group, slot))
            }
            Rows::Found(rows) => rows.get(row).copied(),
        }
    }

    pub(super) fn key(&self, row: usize) -> String {
        match self.slot(row) {
            Some((group, Slot::Section)) => format!("section-{group}"),
            Some((group, Slot::Session(index))) => format!("session-{group}-{index}"),
            None => format!("overview-row-{row}"),
        }
    }

    fn build(&self, m: &Model, row: usize) -> El {
        let (Some(env), Some((group, slot))) = (m.environment(), self.slot(row)) else {
            return el();
        };
        let Some(item) = env.groups.get(group) else {
            return el();
        };
        match slot {
            Slot::Section => section(item),
            Slot::Session(index) => item
                .sessions
                .get(index)
                .map_or_else(el, |session| entry(m, row, group, index, session)),
        }
    }
}

fn section(group: &Group) -> El {
    row()
        .items_center()
        .gap(8.)
        .px(10.)
        .h(ROW)
        .child(crate::shell::sidebar::badge(&group.name))
        .child(
            caption(&group.name, SECONDARY)
                .font(TextStyle::new(12., 500.))
                .min_w(0.)
                .shrink()
                .truncate(),
        )
}

fn entry(m: &Model, position: usize, group: usize, index: usize, session: &Session) -> El {
    let current = m.group == group && m.selected() == Some(index);
    let highlighted = m
        .search
        .as_ref()
        .is_some_and(|search| search.cursor == position);
    let mut button = item(highlighted)
        .h(ROW)
        .child(
            caption(&session.title, INK)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .child(
            caption(&session.detail, SECONDARY)
                .font(TextStyle::new(12., 400.))
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .role("option")
        .checked(highlighted)
        .label(format!("{} · {}", session.title, session.detail))
        .press_on_return()
        .on_press(move |s: &mut State| s.home.open_in_group(group, index));
    if current {
        button = button.child(caption("✓", INK).label("Current session"));
    }
    button
}

pub(super) fn rows(overview: Overview) -> El {
    let keys = overview.clone();
    let count = overview.count;
    col()
        .key(ROWS)
        .role("listbox")
        .label("Sessions")
        .focus_group()
        .no_focus_follows()
        .w_full()
        .gap(GAP)
        .growth(GrowthSpec::default())
        .virtual_rows_version(&overview)
        .virtual_rows(
            count,
            ROW,
            move |_: &State, row| keys.key(row).into(),
            move |s: &State, row| overview.build(&s.home, row),
        )
}

pub(in crate::shell) struct SessionSearch {
    cursor: usize,
    field: TextEdit,
    results: OnceCell<Overview>,
    filter: SessionFilter,
}

impl SessionSearch {
    pub(in crate::shell) fn new(query: &str) -> Self {
        Self {
            cursor: 1,
            field: TextEdit::new(query),
            results: OnceCell::new(),
            filter: SessionFilter::default(),
        }
    }

    pub(in crate::shell) fn invalidate(&mut self) {
        self.filter.invalidate();
        self.cursor = 1;
        self.results.take();
    }

    fn edit(&mut self) -> &mut TextEdit {
        self.results.take();
        &mut self.field
    }

    fn results(&self, env: &Environment) -> &Overview {
        self.results.get_or_init(|| {
            Overview::new(
                env,
                None,
                &self.field.text.trim().to_lowercase(),
                &self.filter,
            )
        })
    }
}

const SEARCH_WIDTH: f32 = 556.;
const SEARCH_HEIGHT: f32 = 448.;
const SEARCH_INSET: f32 = 8.;

fn input(query: &SessionSearch, overview: &Overview) -> El {
    let results = overview.clone();
    let field = text_input(&query.field, TextStyle::new(15., 400.).lh(22.))
        .key("Find sessions")
        .label("Find sessions")
        .single_line()
        .h(22.)
        .min_w(0.)
        .grow(1.)
        .color(color(INK))
        .placeholder("Search sessions", color(MUTED))
        .on_edit_opt(|s: &mut State| s.home.search.as_mut().map(SessionSearch::edit))
        .on_input_change(|s: &mut State, _| {
            if let Some(search) = &mut s.home.search {
                search.cursor = 1;
            }
        })
        .on_input_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            let Some(search) = &mut s.home.search else {
                return false;
            };
            let current = search.cursor;
            let next = match event.key {
                Key::Down => (current + 1..results.count)
                    .find(|i| matches!(results.slot(*i), Some((_, Slot::Session(_))))),
                Key::Up => (1..current)
                    .rev()
                    .find(|i| matches!(results.slot(*i), Some((_, Slot::Session(_))))),
                Key::Enter => {
                    if let Some((group, Slot::Session(index))) = results.slot(current) {
                        s.home.open_in_group(group, index);
                    }
                    return true;
                }
                _ => return false,
            };
            if let Some(index) = next {
                search.cursor = index;
                tx.scroll_center_unless_visible_in_instant("session-search", results.key(index));
            }
            true
        });
    row()
        .items_center()
        .h(48.)
        .px(12.)
        .gap(10.)
        .child(
            rune::icon(crate::ui::glyphs::Glyph::Search.or(&ui::SEARCH), 18.)
                .color(color(SECONDARY)),
        )
        .child(field)
        .child(
            caption("Esc", SECONDARY)
                .font(TextStyle::new(11., 500.))
                .px(6.)
                .py(3.)
                .radius(4.)
                .border(1., wash().alpha(0.14)),
        )
}

fn divider() -> El {
    el().w_full().h(1.).fill(wash().alpha(0.1))
}

pub(super) fn search(m: &Model, width: f32, height: f32) -> El {
    let (Some(env), Some(query)) = (m.environment(), m.search.as_ref()) else {
        return el();
    };
    let filter = query.field.text.trim();
    let overview = query.results(env);
    let results = if overview.count == 0 {
        let message = if filter.is_empty() {
            "No saved sessions"
        } else {
            "No matching sessions"
        };
        el().key("session-search-empty")
            .center()
            .h(80.)
            .child(caption(message, SECONDARY))
    } else {
        col()
            .key(format!("session-results-{filter}"))
            .min_h(0.)
            .shrink()
            .py(6.)
            .scroll(ScrollSpec::default())
            .child(rows(overview.clone()))
    };
    let w = SEARCH_WIDTH.min((width - 2. * SEARCH_INSET).max(0.));
    let top = (height * 0.12).min(88.);
    let mut menu = super::menu_surface()
        .key("session-search")
        .role("dialog")
        .label("Session search")
        .absolute((width - w) / 2., top)
        .w(w)
        .max_h(SEARCH_HEIGHT.min((height - top - SEARCH_INSET).max(0.)))
        .px(SEARCH_INSET)
        .radius(14.)
        .child(input(query, overview))
        .child(divider())
        .child(results);
    if overview.count > 0 {
        menu = menu.child(divider()).child(
            row()
                .items_center()
                .px(10.)
                .h(34.)
                .gap(16.)
                .child(ui::tokens::label("↑ ↓  Navigate", 12., SECONDARY))
                .child(ui::tokens::label("↵  Open", 12., SECONDARY)),
        );
    }
    super::switcher::overlay_menu(menu, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::profile::{self, Profile},
        test_support::press,
        ui::Load,
        view as app_view, WINDOW,
    };
    use rune::{Env, Runtime};

    const GROUPS: usize = 3;
    const SESSIONS: usize = 2_000;
    const NEEDLE: &str = "needle";
    const NEEDLE_GROUP: usize = 2;
    const NEEDLE_SESSION: usize = 1_500;
    const SCROLL: f32 = 4_000.;
    const SCROLLS: usize = 40;
    const FRAME: f64 = 1. / 60.;

    fn group(index: usize) -> Group {
        Group {
            name: format!("Project {index}"),
            sessions: (0..SESSIONS)
                .map(|session| profile::Session {
                    title: if index == NEEDLE_GROUP && session == NEEDLE_SESSION {
                        format!("Find the {NEEDLE}")
                    } else {
                        format!("Session {session}")
                    },
                    ..profile::Session::default()
                })
                .collect(),
            ..Group::default()
        }
    }

    fn environment() -> Environment {
        Environment {
            groups: (0..GROUPS).map(group).collect(),
            ..Environment::default()
        }
    }

    fn scene(query: Option<&str>) -> Runtime<State> {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![environment()],
            ..Profile::default()
        });
        state.home.menu = crate::shell::Menu::SessionSearch;
        state.home.search = Some(SessionSearch::new(query.unwrap_or_default()));
        let mut rt = Runtime::new(
            state,
            app_view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt
    }

    fn built(rt: &Runtime<State>) -> usize {
        (0..GROUPS)
            .flat_map(|group| (0..SESSIONS).map(move |session| (group, session)))
            .filter(|(group, session)| rt.find(&format!("session-{group}-{session}")).is_some())
            .count()
    }

    #[test]
    fn an_empty_query_indexes_sections_and_sessions_by_group() {
        let env = environment();
        let overview = Overview::new(&env, None, "", &SessionFilter::default());
        assert_eq!(overview.count, GROUPS * (SESSIONS + 1));
        assert_eq!(overview.slot(0), Some((0, Slot::Section)));
        assert_eq!(overview.slot(1), Some((0, Slot::Session(0))));
        assert_eq!(overview.slot(SESSIONS + 1), Some((1, Slot::Section)));
        assert_eq!(
            overview.key(overview.count - 1),
            format!("session-2-{}", SESSIONS - 1)
        );
        assert_eq!(overview.slot(overview.count), None);
    }

    #[test]
    fn a_project_only_overview_skips_other_groups_and_empty_ones() {
        let mut env = environment();
        env.groups[0].sessions.clear();
        assert_eq!(
            Overview::new(&env, Some(0), "", &SessionFilter::default()).count,
            0
        );
        let overview = Overview::new(&env, None, "", &SessionFilter::default());
        assert_eq!(overview.count, (GROUPS - 1) * (SESSIONS + 1));
        assert_eq!(overview.key(0), "section-1");
        let only = Overview::new(&env, Some(2), "", &SessionFilter::default());
        assert_eq!(only.key(0), "section-2");
        assert_eq!(only.count, SESSIONS + 1);
    }

    #[test]
    fn a_query_keeps_only_matching_sessions_under_their_section() {
        let env = environment();
        let overview = Overview::new(&env, None, NEEDLE, &SessionFilter::default());
        assert_eq!(overview.count, 2);
        assert_eq!(overview.key(0), format!("section-{NEEDLE_GROUP}"));
        assert_eq!(
            overview.key(1),
            format!("session-{NEEDLE_GROUP}-{NEEDLE_SESSION}")
        );
        let named = Overview::new(&env, None, "project 1", &SessionFilter::default());
        assert_eq!(named.count, SESSIONS + 1);
        assert_eq!(named.key(0), "section-1");
    }

    #[test]
    fn thousands_of_sessions_build_only_the_rows_on_screen() {
        let mut rt = scene(None);
        assert!(rt.find("section-0").is_some());
        assert!(rt.find("session-0-0").is_some());
        let visible = built(&rt);
        assert!(visible > 0 && visible < SESSIONS / 10, "built {visible}");
        assert!(rt.find(&format!("session-2-{}", SESSIONS - 1)).is_none());
        let (x, y) = rt.find("session-0-0").unwrap_or_default();
        for _ in 0..SCROLLS {
            rt.wheel(x, y, -SCROLL);
            rt.frame(FRAME);
        }
        assert!(rt.find("session-0-0").is_none());
        assert!(built(&rt) < SESSIONS / 10);
    }

    #[test]
    fn a_search_over_thousands_of_sessions_shows_the_match_and_opens_it() {
        let mut rt = scene(Some(NEEDLE));
        let key = format!("session-{NEEDLE_GROUP}-{NEEDLE_SESSION}");
        assert!(rt.find(&format!("section-{NEEDLE_GROUP}")).is_some());
        assert!(rt.find("section-0").is_none());
        assert_eq!(built(&rt), 1);
        press(&mut rt, &key);
        assert_eq!(rt.state.home.group, NEEDLE_GROUP);
        assert_eq!(rt.state.home.selected(), Some(NEEDLE_SESSION));
    }

    #[test]
    fn a_search_without_matches_says_so() {
        let rt = scene(Some("nothing like this"));
        assert!(rt.find("session-overview-rows").is_none());
        assert!(rt.find("session-0-0").is_none());
    }

    #[test]
    fn the_results_index_is_reused_until_the_query_or_profile_changes() {
        let mut env = environment();
        let mut search = SessionSearch::new(NEEDLE);
        let initial = search.results(&env).clone();
        let (Rows::Found(first), Rows::Found(same)) = (&initial.rows, &search.results(&env).rows)
        else {
            unreachable!()
        };
        assert!(Rc::ptr_eq(first, same));
        search.edit().replace_text(" Project 1 ");
        assert_eq!(search.results(&env).count, SESSIONS + 1);
        env.groups[1].sessions.clear();
        search.invalidate();
        assert_eq!(search.results(&env).count, 0);
    }

    #[test]
    fn sidebar_search_opens_over_the_chat_and_enter_chooses_the_filtered_session() {
        let mut rt = scene(None);
        rt.update(|s, _| {
            s.home.menu = crate::shell::Menu::Closed;
            s.home.search = None;
        });
        rt.frame(FRAME);
        press(&mut rt, "Search sessions");
        assert!(!rt.state.palette.open);
        assert!(rt.find("home-session-detail").is_some());
        assert!(rt.find("Find sessions").is_some());
        rt.key(KeyEvent {
            key: Key::Text(NEEDLE.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(FRAME);
        assert_eq!(built(&rt), 1);
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: rune::Mods::default(),
        });
        rt.frame(FRAME);
        assert_eq!(rt.state.home.group, NEEDLE_GROUP);
        assert_eq!(rt.state.home.selected(), Some(NEEDLE_SESSION));
        assert!(rt.find("session-search").is_none());
    }

    #[test]
    fn search_keeps_typing_focus_while_navigating_the_centered_results() {
        use crate::test_support::key;
        let mut rt = scene(None);
        let ([x, top, w, h], _) = rt.presented("session-search").unwrap_or_default();
        assert!((x + w / 2. - WINDOW.0 / 2.).abs() < 1.);
        assert!(top > 0. && top + h < WINDOW.1);
        press(&mut rt, "Find sessions");
        for _ in 0..15 {
            key(&mut rt, Key::Down);
        }
        key(&mut rt, Key::Up);
        for _ in 0..20 {
            rt.frame(FRAME);
        }
        assert_eq!(rt.state.home.search.as_ref().map(|s| s.cursor), Some(15));
        let (_, y) = rt.find("session-0-14").unwrap_or_default();
        assert!(y > top && y < top + h, "{y} outside {top} + {h}");
        key(&mut rt, Key::Text(NEEDLE.into()));
        assert_eq!(built(&rt), 1);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.home.selected(), Some(NEEDLE_SESSION));
    }

    #[test]
    fn closing_search_returns_to_the_same_composer_without_sending() {
        let mut rt = scene(None);
        rt.update(|s, _| {
            s.home.navigate(crate::Page::NewChat);
            s.home.start_chat.draft.replace_text("Keep my draft");
        });
        rt.frame(FRAME);
        press(&mut rt, "Search sessions");
        rt.key(KeyEvent {
            key: Key::Text("impossible match".into()),
            mods: rune::Mods::default(),
        });
        rt.frame(FRAME);
        assert!(rt.find("session-search-empty").is_some());
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: rune::Mods::default(),
        });
        rt.frame(FRAME);
        assert!(rt.find("session-search").is_some());
        rt.update(|s, tx| {
            assert!(crate::on_key(
                s,
                &KeyEvent {
                    key: Key::Escape,
                    mods: rune::Mods::default()
                },
                tx
            ));
        });
        rt.frame(FRAME);
        assert!(rt.find("session-search").is_none());
        assert_eq!(rt.state.home.page, crate::Page::NewChat);
        assert_eq!(rt.state.home.start_chat.draft.text, "Keep my draft");
        assert!(rt.find("new-chat-draft").is_some());
    }
}
