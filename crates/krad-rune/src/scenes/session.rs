pub(crate) mod changes;
pub(crate) mod composer;
mod indicators;
use crate::ui::side_tabs::selection;
mod timeline;

use crate::ui::tokens::{
    button, icon, ink, label, mono, BG, DIM, FG, HOME, NEW_SESSION, PANEL, RAISED, SEARCH, SOFT,
};
use crate::{Page, State};
use rune::{col, el, row, spacer, Color, Cx, El, TextStyle};

const AMBER: u32 = 0x00f2_cf76;
const GREEN: u32 = 0x006b_d586;
const RED: u32 = 0x00f1_7471;
const TABS: [(&str, &str); 5] = [
    ("K", "Split runtime from UI"),
    ("K", "ACP v2 transport"),
    ("A", "Atria table renderer"),
    ("K", "Fix SSH reconnect"),
    ("N", "Nervo impact graph"),
];
const REPLY:&str="Added a bounded channel in front of the bus. Publishers now wait when 256 events are queued instead of dropping them, and the views read in batches of 32 per frame, so a burst from three agents no longer stalls the sidebar. I asked the bus worker to run its tests before I merge.";
const PROMPT: &str = "Now add backpressure to the bus and have the bus worker run its tests.";
const STREAM_START: f64 = 2.7;
const STREAM_STEP: f64 = 0.016;
const WORKER_STEP: f64 = 2.4;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Phase {
    #[default]
    Idle,
    Working,
    Streaming,
    Done,
    Permission,
    Testing,
    Merged,
    Denied,
}
#[derive(Default)]
pub(crate) struct Model {
    pub(crate) sidebar: bool,
    tab: usize,
    pub(crate) terminal: bool,
    tools: bool,
    pub(crate) picker: Option<usize>,
    selection: usize,
    phase: Phase,
    clock: f64,
    elapsed: f64,
    visible: usize,
    copy_left: f64,
}

impl Model {
    fn worker_step(&self) -> usize {
        if self.clock < WORKER_STEP {
            0
        } else if self.clock < 2. * WORKER_STEP {
            1
        } else {
            2
        }
    }
    fn advance(&mut self, dt: f64) -> bool {
        let old = (
            self.worker_step(),
            self.phase,
            self.visible,
            self.copy_left > 0.,
            self.elapsed < 0.9,
            self.elapsed < 1.8,
        );
        self.clock = (self.clock + dt) % (WORKER_STEP * 3.);
        self.copy_left = (self.copy_left - dt).max(0.);
        self.elapsed += dt;
        match self.phase {
            Phase::Working | Phase::Streaming | Phase::Done if self.elapsed >= STREAM_START => {
                let mut next = 0;
                let mut step = STREAM_START + STREAM_STEP;
                while next < REPLY.len() && step <= self.elapsed {
                    next += 3;
                    step += STREAM_STEP;
                }
                self.visible = next.min(REPLY.len());
                self.phase = if self.visible < REPLY.len() {
                    Phase::Streaming
                } else if self.elapsed < step - STREAM_STEP + 0.7 {
                    Phase::Done
                } else {
                    Phase::Permission
                };
            }
            Phase::Testing if self.elapsed >= 2.6 => self.phase = Phase::Merged,
            _ => {}
        }
        old != (
            self.worker_step(),
            self.phase,
            self.visible,
            self.copy_left > 0.,
            self.elapsed < 0.9,
            self.elapsed < 1.8,
        )
    }
}

pub(crate) fn next_update(m: &Model) -> f64 {
    let worker = WORKER_STEP - m.clock % WORKER_STEP;
    let phase = match m.phase {
        Phase::Working | Phase::Streaming | Phase::Done => STREAM_STEP,
        Phase::Testing => (2.6 - m.elapsed).max(0.),
        _ => worker,
    };
    let next = phase.min(worker);
    if m.copy_left > 0. {
        next.min(m.copy_left)
    } else {
        next
    }
}

pub(crate) fn tick(s: &mut State, dt: f64) -> bool {
    s.session.advance(dt)
}

fn badge(letter: &str) -> El {
    el().size(18., 18.)
        .radius(4.)
        .center()
        .fill(ink(0x003a_3a3a))
        .child(label(letter, 11., 0x00db_dbdb).font(TextStyle::new(11., 600.).lh(18.)))
}
fn dot(color: u32) -> El {
    el().size(6., 6.).radius(3.).fill(ink(color))
}
fn tab(m: &Model, i: usize, side: bool) -> El {
    let (letter, title) = TABS[i];
    let mut item = button(title)
        .w(if side { 228. } else { 164. })
        .px(if side { 8. } else { 10. })
        .gap(if side { 10. } else { 8. })
        .child(badge(letter))
        .child(
            el().w(if side { 168. } else { 104. })
                .h(20.)
                .clip_rounded(0.)
                .mask_fade_x(0., 0.2)
                .child(label(title, 13., if i == m.tab { FG } else { SOFT }).absolute(0., 0.)),
        )
        .on_press(move |s: &mut State| {
            s.session.tab = i;
            s.open(Page::Session);
        });
    if side && i == m.tab {
        item = item.fill(ink(RAISED));
    }
    let indicator = match i {
        0 if m.phase == Phase::Permission => Some(AMBER),
        1 => Some(0x003b_5cf6),
        3 => Some(RED),
        _ => None,
    };
    item.child(indicator.map_or_else(|| el().size(6., 6.), dot))
}
pub(crate) fn titlebar(m: &Model, new_chat: bool, chrome: rune::ChromeInsets) -> El {
    let mut bar = crate::ui::title_row(chrome)
        .child(
            crate::ui::button("Toggle sidebar", &crate::ui::MENU)
                .on_press(|s: &mut State| s.session.sidebar = !s.session.sidebar),
        )
        .child(
            crate::ui::button("All sessions", &crate::ui::GRID)
                .on_press(|s: &mut State| s.session.sidebar = true),
        )
        .child(
            crate::ui::button("Search sessions", &crate::ui::SEARCH)
                .on_press(crate::scenes::new_chat::open),
        )
        .child(el().key("title-gap").w(0.));
    if new_chat {
        bar = bar
            .child(
                button("New chat")
                    .w(164.)
                    .fill(ink(RAISED))
                    .px(10.)
                    .gap(8.)
                    .child(badge("K"))
                    .child(label("New chat", 13., FG))
                    .child(spacer()),
            )
            .child(
                button(TABS[0].1)
                    .w(164.)
                    .gap(8.)
                    .px(10.)
                    .child(badge("K").w(9.7))
                    .child(label(TABS[0].1, 13., SOFT))
                    .on_press(|s: &mut State| {
                        s.session.tab = 0;
                        s.open(Page::Session);
                    }),
            )
            .child(spacer().key("title-space"));
        return crate::scenes::chrome::window_end(bar, chrome);
    }
    if !m.sidebar {
        let left =
            chrome.leading + 120. + 168. * f32::from(u8::try_from(m.tab).unwrap_or_default());
        bar = bar.child(selection("active-session", left, 6.));
        for i in 0..TABS.len() {
            bar = bar.child(tab(m, i, false));
        }
        bar = bar.child(
            button("New session")
                .w(32.)
                .child(icon(
                    crate::ui::glyphs::Mark::new(crate::ui::glyphs::Glyph::Add, "M8 3v10M3 8h10"),
                    16.,
                    DIM,
                ))
                .on_press(|s: &mut State| s.open(Page::NewChat)),
        );
    }
    bar = bar.child(spacer().key("title-space"));
    crate::ui::finish_bar(bar, chrome, 0.)
}
pub(crate) fn sidebar(m: &Model) -> El {
    let mut list = col().w(240.).px(4.).py(4.).gap(2.);
    for (name, path) in [
        ("Home", HOME),
        ("Search", SEARCH),
        ("Create session", NEW_SESSION),
    ] {
        list = list.child(
            button(name)
                .w(228.)
                .px(8.)
                .gap(10.)
                .child(icon(path, 16., SOFT))
                .child(label(
                    match name {
                        "Search" => "Search sessions",
                        "Create session" => "New session",
                        _ => name,
                    },
                    14.,
                    SOFT,
                ))
                .child(spacer())
                .on_press(move |s: &mut State, tx: &mut rune::Tx| match name {
                    "Search" => crate::scenes::new_chat::open(s, tx),
                    "Create session" => s.open(Page::NewChat),
                    _ => s.open(Page::Session),
                }),
        );
    }
    list = list.child(el().h(10.));
    for i in 0..TABS.len() {
        list = list.child(tab(m, i, true));
    }
    list
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.session;
    let width = if m.sidebar { 576. } else { 816. };
    let chat = col()
        .key("session-chat")
        .animated_width(width, crate::ui::motion::SETTLE)
        .h_full()
        .radius(10.)
        .fill(ink(PANEL))
        .child(timeline::header(m))
        .child(timeline::messages(m, width))
        .child(composer::dock(m, width, cx.is_reduced_motion()));
    let mut body = row().px(8.).h(crate::ui::content_height(cx));
    let mut rail = el()
        .key("session-rail")
        .animated_width(if m.sidebar { 240. } else { 0. }, crate::ui::motion::SETTLE)
        .clip_rounded(0.);
    if m.sidebar {
        rail = rail.child(sidebar(m));
    }
    body = body.child(rail);
    body = body
        .child(chat)
        .child(el().w(8.))
        .child(changes::panel(m.terminal));
    col()
        .w_full()
        .h_full()
        .fill(ink(BG))
        .child(titlebar(m, false, cx.chrome_insets()))
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_code_keeps_the_copy_action_aligned_across_scales() -> Result<(), &'static str> {
        let copy_top = |scale| {
            let mut state = State::default();
            state.open(Page::Session);
            let mut rt = rune::Runtime::new(
                state,
                crate::view,
                crate::WINDOW,
                rune::Env::new(true, scale),
            );
            rt.add_static_font(include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"));
            rt.add_static_font(include_bytes!(
                "../../../../assets/fonts/IBMPlexMono-Regular.ttf"
            ));
            rt.set_font_families(crate::FONT_FAMILIES.0, crate::FONT_FAMILIES.1);
            rt.frame(0.);
            rt.presented("Copy reply")
                .map(|([_, top, _, _], _)| top)
                .ok_or("missing copy action")
        };
        let standard = copy_top(1.)?;
        let retina = copy_top(2.)?;
        assert!(
            (standard.round() - retina).abs() < 0.01,
            "standard {standard}, retina {retina}"
        );
        Ok(())
    }

    #[test]
    fn permission_follows_the_complete_reply() {
        let mut m = Model {
            phase: Phase::Working,
            ..Model::default()
        };
        m.advance(2.);
        assert!(m.phase == Phase::Working);
        m.advance(1.);
        assert!(m.phase == Phase::Streaming && m.visible > 0);
        m.advance(2.);
        assert_eq!(m.visible, REPLY.len());
        assert!(m.phase == Phase::Permission);
    }

    #[test]
    fn switch_tabs_and_run_the_permission_flow() {
        use crate::test_support::{press, scene};
        let mut rt = scene(Page::Session);
        press(&mut rt, "Terminal");
        assert!(rt.state.session.terminal);
        press(&mut rt, "Model");
        press(&mut rt, "Claude Sonnet 5.5");
        assert_eq!(rt.state.session.selection, 1);
        press(&mut rt, "Send");
        assert!(rt.state.session.phase == Phase::Working);
        rt.update(|s, _| {
            tick(s, 5.);
        });
        rt.frame(1. / 60.);
        for _ in 0..30 {
            rt.frame(1. / 60.);
        }
        press(&mut rt, "Allow once");
        assert!(rt.state.session.phase == Phase::Testing);
        tick(&mut rt.state, 3.);
        assert!(rt.state.session.phase == Phase::Merged);
    }
}
