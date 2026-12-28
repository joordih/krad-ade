use crate::features::extension_view;
use crate::runtime::extensions::Content;
use crate::shell::content::menu_surface;
use crate::shell::Model;
use crate::ui::plain_text::plain_title;
use crate::ui::BAR_HEIGHT;
use crate::State;
use rune::{el, Align, Cx, El, ScrollSpec, Side};

pub(super) const KEY: &str = "extension-popover";
const BACKDROP: &str = "extension-popover-backdrop";
const LOADING: &str = "Loading…";
const MIN_WIDTH: f32 = 220.;
const MAX_WIDTH: f32 = 420.;
const MIN_HEIGHT: f32 = 48.;
const MAX_HEIGHT: f32 = 560.;
const GAP: f32 = 4.;
const EDGE: f32 = 8.;

fn tallest(window: f32) -> f32 {
    (window - BAR_HEIGHT - GAP - 2. * EDGE).clamp(MIN_HEIGHT, MAX_HEIGHT)
}

fn close(s: &mut State) {
    s.home.extensions.close_popover();
}

pub(in crate::shell) fn view(m: &Model, cx: &Cx<State>) -> Option<El> {
    let open = m.extensions.popover()?;
    let (width, height) = cx.window_size();
    let content = match open.content {
        Content::Loading => extension_view::message(LOADING),
        Content::Shown(view) => extension_view::view(view),
        Content::Failed(problem) => extension_view::message(problem),
    };
    let panel = menu_surface()
        .key(KEY)
        .role("dialog")
        .label(plain_title(open.title))
        .focusable(true)
        .on_escape(|s: &mut State, _| close(s))
        .hit()
        .min_w(MIN_WIDTH)
        .max_w(MAX_WIDTH)
        .min_h(MIN_HEIGHT)
        .max_h(tallest(height))
        .scroll(ScrollSpec::default())
        .child(content);
    let backdrop = el()
        .key(BACKDROP)
        .w_full()
        .h_full()
        .on_press(|s: &mut State| close(s));
    let is_button_shown =
        crate::shell::header::extension_buttons(m, cx.chrome_insets(), width).has(&open.button);
    let (panel, backdrop) = if is_button_shown {
        (
            panel
                .anchored(open.button.clone(), Side::Bottom, Align::Center, GAP)
                .anchored_margin(EDGE)
                .focus_return(open.button.clone()),
            backdrop.anchored_backdrop(open.button),
        )
    } else {
        let corner = [width - EDGE, BAR_HEIGHT, 0., 0.];
        (
            panel
                .anchored_rect(corner, Side::Bottom, Align::End, GAP)
                .anchored_margin(EDGE),
            backdrop.absolute(0., 0.),
        )
    };
    Some(
        el().absolute(0., 0.)
            .w_full()
            .h_full()
            .child(backdrop)
            .child(panel),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popover_fits_under_the_titlebar_and_never_gets_too_tall() {
        let near = |own: f32, wanted: f32| (own - wanted).abs() < f32::EPSILON;
        assert!(near(tallest(2000.), MAX_HEIGHT));
        assert!(near(tallest(400.), 400. - BAR_HEIGHT - GAP - 2. * EDGE));
        assert!(near(tallest(40.), MIN_HEIGHT));
    }
}
