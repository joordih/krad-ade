use super::motion::{INSTANT, POP, SNAP};
use crate::State;
use rune::{el, icon, row, Color, El, Icon, Titlebar, Tx};
pub(crate) static MENU: Icon = Icon::svg(
    "krad-menu",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" style="flex:none"><path d="M2.5 4h11M2.5 8h11M2.5 12h11"></path></svg>"#,
);
pub(crate) static GRID: Icon = Icon::svg(
    "krad-grid",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" style="flex:none"><rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1"></rect><rect x="9" y="2.5" width="4.5" height="4.5" rx="1"></rect><rect x="2.5" y="9" width="4.5" height="4.5" rx="1"></rect><path d="M11.25 9v4.5M9 11.25h4.5"></path></svg>"#,
);
pub(crate) static SEARCH: Icon = Icon::svg(
    "krad-search",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" style="flex:none"><circle cx="7" cy="7" r="4.5"></circle><path d="M10.5 10.5 14 14"></path></svg>"#,
);
pub(crate) static SETTINGS: Icon = Icon::svg(
    "krad-settings",
    r#"<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"><path d="M6.5 1h3l.5 1.8 1.2.7 1.8-.4 1.5 2.6-1.3 1.4v1.8l1.3 1.4-1.5 2.6-1.8-.4-1.2.7L9.5 15h-3L6 13.2l-1.2-.7-1.8.4-1.5-2.6 1.3-1.4V7.1L1.5 5.7 3 3.1l1.8.4L6 2.8Z"/><circle cx="8" cy="8" r="2.4"/></svg>"#,
);
pub(crate) static BELL: Icon = Icon::svg(
    "krad-bell",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" style="flex:none"><path d="M4 11V7a4 4 0 0 1 8 0v4l1 1.5H3L4 11ZM6.5 14h3"></path></svg>"#,
);
static MINIMIZE: Icon = Icon::svg(
    "krad-minimize",
    r#"<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor"><path d="M1 6h10"></path></svg>"#,
);
static MAXIMIZE: Icon = Icon::svg(
    "krad-maximize",
    r#"<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor"><rect x="1.5" y="1.5" width="9" height="9" rx="1"></rect></svg>"#,
);
pub(crate) static CLOSE: Icon = Icon::svg(
    "krad-close",
    r#"<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor"><path d="m1.5 1.5 9 9m0-9-9 9"></path></svg>"#,
);
pub(crate) const INK: u32 = 0xfa_fafa;
pub(crate) const SECONDARY: u32 = 0xae_aeae;
pub(crate) const MUTED: u32 = 0x80_8080;
pub(crate) const SURFACE: u32 = 0x16_1616;
pub(crate) const SELECTED: u32 = 0x24_2424;
pub(crate) const BACKDROP: u32 = 0x08_0808;
pub(crate) const ONLINE: u32 = 0x6b_d586;
pub(crate) const WAITING: u32 = 0xf2_cf76;
pub(crate) const DIM: u32 = 0x5c_5c5c;
pub(crate) const BAR_HEIGHT: f32 = 44.;
const REPLACES_NATIVE_TITLEBAR: bool = cfg!(target_os = "windows");
pub(crate) const GUTTER: f32 = 8.;
pub(crate) const CONTROL: f32 = 32.;
pub(crate) const RADIUS: f32 = 6.;
const PRESSED_SCALE: f32 = 0.92;
const HOVERED_ICON_SCALE: f32 = 1.08;
const HOVER: u32 = 0xffff_ff0f;

pub(crate) fn label(value: &'static str, color: u32) -> El {
    super::tokens::label(value, 13., color)
}
fn responsive(button: El, hover: Color, shape: El) -> El {
    button
        .center()
        .radius(RADIUS)
        .hover_fill(hover)
        .press_scale(PRESSED_SCALE)
        .press_motion(INSTANT, POP)
        .child(
            shape
                .group_color(crate::ui::theme::color(INK))
                .group_scale(HOVERED_ICON_SCALE)
                .group_motion(INSTANT, SNAP),
        )
}
pub(crate) fn button(name: &'static str, shape: &'static Icon) -> El {
    responsive(
        el().key(name)
            .label(name)
            .focusable(true)
            .size(CONTROL, CONTROL),
        crate::ui::theme::overlay(HOVER),
        icon(shape, 16.).color(crate::ui::theme::color(SECONDARY)),
    )
}
fn window_controls() -> El {
    let mut controls = row().gap(2.);
    let hover = crate::ui::theme::overlay(HOVER);
    let closing = crate::ui::theme::color(super::tokens::RED);
    let actions: [(_, _, _, fn(&mut Tx)); 3] = [
        ("Minimize", &MINIMIZE, hover, Tx::minimize),
        ("Maximize", &MAXIMIZE, hover, Tx::toggle_maximized),
        ("Close", &CLOSE, closing, Tx::close_window),
    ];
    for (name, shape, hover, action) in actions {
        controls = controls.child(
            responsive(
                el().size(40., CONTROL).label(name),
                hover,
                icon(shape, 12.).color(crate::ui::theme::color(MUTED)),
            )
            .on_press(move |_: &mut State, tx: &mut Tx| action(tx)),
        );
    }
    controls
}
pub(crate) fn dot(color: u32) -> El {
    el().size(6., 6.)
        .radius(3.)
        .fill(crate::ui::theme::color(color))
}
pub(crate) fn titlebar() -> Option<Titlebar> {
    REPLACES_NATIVE_TITLEBAR.then(|| Titlebar::new(BAR_HEIGHT).controls(false))
}
pub(crate) fn title_row(chrome: rune::ChromeInsets) -> El {
    let bar = row()
        .h(BAR_HEIGHT)
        .pl(GUTTER + chrome.leading)
        .pr(GUTTER + chrome.trailing)
        .gap(4.)
        .items_center();
    if REPLACES_NATIVE_TITLEBAR {
        bar.window_drag()
    } else {
        bar
    }
}
pub(crate) fn content_height(cx: &rune::Cx<State>) -> f32 {
    (cx.window_size().1 - BAR_HEIGHT - GUTTER).max(0.)
}
pub(crate) fn finish_bar(bar: El, chrome: rune::ChromeInsets, gap: f32) -> El {
    if chrome.leading > 0. || chrome.trailing > 0. {
        bar
    } else {
        bar.child(window_controls().key("window-controls").ml(gap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{test_support::FRAME, WINDOW};
    use rune::{Env, Runtime, TitlebarAction};

    #[test]
    fn only_the_empty_bar_moves_a_window_without_its_native_titlebar() {
        rune::ensure_el_hooks();
        let mut rt = Runtime::new(
            State::default(),
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        let mut action_at = |x: f32, y: f32| {
            rt.pointer_down(x, y);
            let action = rt.take_titlebar_action();
            rt.pointer_up(x, y);
            rt.frame(FRAME);
            action
        };
        let middle = BAR_HEIGHT / 2.;
        assert_eq!(
            action_at(WINDOW.0 / 2., middle),
            REPLACES_NATIVE_TITLEBAR.then_some(TitlebarAction::Drag)
        );
        assert_eq!(action_at(GUTTER + CONTROL / 2., middle), None);
    }
}
