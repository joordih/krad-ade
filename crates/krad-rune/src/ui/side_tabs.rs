use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{button, icon, ink, label, DIM, FG, RAISED, SOFT},
    State,
};
use rune::{el, row, spacer, El};
pub(crate) fn selection(key: &'static str, x: f32, y: f32) -> El {
    el().key(key)
        .size(164., 32.)
        .radius(6.)
        .fill(ink(RAISED))
        .absolute(x, y)
        .frame_motion(crate::ui::motion::SNAP)
}
const SIDE_TABS: &str = "Session side panel";
pub(crate) const TAB_WIDTH: f32 = 164.;
const TAB_GAP: f32 = 4.;
const ICON_ROOM: f32 = 112.;
const TABS_PAD: f32 = 10.;
pub(crate) const FILES_CHANGED: &str = "Files changed";
const TERMINAL: &str = "Terminal";

fn files_label(count: usize) -> String {
    match count {
        1 => "1 file".into(),
        _ => format!("{count} files"),
    }
}

pub(crate) fn tabs(
    active: bool,
    count: Option<usize>,
    chip: f32,
    select: fn(&mut State, bool),
) -> El {
    let mut list = row()
        .key("side-tabs")
        .label(SIDE_TABS)
        .role("tablist")
        .focus_group()
        .no_focus_follows()
        .focus_group_active(if active { TERMINAL } else { FILES_CHANGED })
        .gap(TAB_GAP)
        .center_y();
    for (is_terminal, title, path) in [
        (false, FILES_CHANGED, Mark::new(Glyph::Diff, "M7 2v5M4.5 4.5h5M4.5 11h5")),
        (
            true,
            TERMINAL,
            Mark::new(Glyph::Command, "M3 2.5h8q1.5 0 1.5 1.5v6q0 1.5-1.5 1.5H3Q1.5 11.5 1.5 10V4Q1.5 2.5 3 2.5ZM4 5.5 6 7 4 8.5M7.5 9H10"),
        ),
    ] {
        let selected = active == is_terminal;
        let color = if selected { FG } else { SOFT };
        let compact = chip < TAB_WIDTH || count.is_some_and(|n| n >= 100);
        let caption = if compact && !is_terminal { "Files" } else { title };
        let mut tab = button(title)
            .role("tab")
            .checked(selected)
            .w(chip)
            .min_w(0.)
            .px(if chip < ICON_ROOM { 6. } else { 10. })
            .gap(if chip < ICON_ROOM { 4. } else { 8. })
            .children((chip >= ICON_ROOM).then(|| icon(path, 14., color)))
            .child(label(caption, 14., color).truncate_fade())
            .on_press(move |s: &mut State| select(s, is_terminal));
        if let Some(value) = count.filter(|_| !is_terminal) {
            tab = tab
                .description(files_label(value))
                .child(label(value.to_string(), 14., DIM));
        }
        list = list.child(tab.child(spacer()));
    }
    let offset = if active { chip + TAB_GAP } else { 0. };
    row()
        .h(52.)
        .px(TABS_PAD)
        .gap(TAB_GAP)
        .center_y()
        .child(selection("side-tab", TABS_PAD + offset, TABS_PAD).w(chip))
        .child(list)
}

#[cfg(test)]
mod tests {
    use super::{files_label, tabs, TAB_WIDTH};
    use crate::test_support::{chosen, enter, focused, key, semantics};
    use crate::{State, WINDOW};
    use rune::{Env, Key, Runtime};
    const FILES: &str = "Files changed";
    const TERMINAL: &str = "Terminal";

    fn scene() -> Runtime<State> {
        let mut rt = Runtime::new(
            State::default(),
            |s: &State, _| {
                tabs(s.session.terminal, Some(4), TAB_WIDTH, |s, terminal| {
                    s.session.terminal = terminal;
                })
            },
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

    #[test]
    fn side_tabs_are_a_tablist_that_marks_the_open_panel() {
        let rt = scene();
        let list = semantics(&rt, "side-tabs");
        assert_eq!(
            (&list["o"], &list["t"]),
            (&"tablist".into(), &"Session side panel".into())
        );
        assert_eq!(semantics(&rt, FILES)["o"], "tab");
        assert_eq!(semantics(&rt, FILES)["d"], "4 files");
        assert_eq!(chosen(&rt), [true, false]);
    }

    #[test]
    fn keyboard_moves_between_side_tabs_and_opens_on_enter_only() {
        let mut rt = scene();
        assert_eq!(enter(&mut rt, FILES).as_deref(), Some(FILES));
        key(&mut rt, Key::Right);
        assert_eq!(focused(&rt).as_deref(), Some(TERMINAL));
        assert!(!rt.state.session.terminal);
        key(&mut rt, Key::Enter);
        assert!(rt.state.session.terminal);
        assert_eq!(chosen(&rt), [false, true]);
        assert_eq!(focused(&rt).as_deref(), Some(TERMINAL));
        key(&mut rt, Key::Left);
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!(chosen(&rt), [true, false]);
    }

    #[test]
    fn changed_files_count_reads_in_singular_and_plural() {
        assert_eq!(
            [0, 1, 4].map(files_label),
            ["0 files", "1 file", "4 files"].map(String::from)
        );
    }
}
