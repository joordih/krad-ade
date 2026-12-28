use crate::features::extension_view::{MenuSpot, OpenId, ShownMenu, ViewInput};
use crate::shell::content::{caption, item, menu_surface};
use crate::shell::Model;
use crate::ui::INK;
use crate::State;
use krad_extensions::api::view::{ItemAction, ViewEvent};
use krad_extensions::api::NodeKey;
use krad_palette::tokens::{SPACE_1, SPACE_1_5};
use rune::{el, Align, Cx, El, ScrollSpec, Side, Tx};

const KEY: &str = "extension-item-menu";
const BACKDROP: &str = "extension-item-menu-backdrop";
const MIN_WIDTH: f32 = 180.;
const MAX_WIDTH: f32 = 320.;
const MAX_HEIGHT: f32 = 420.;
const EDGE: f32 = 8.;

fn close(s: &mut State, view: OpenId, tx: &mut Tx) {
    s.home.extension_input(view, ViewInput::CloseMenu, tx);
}

fn choice(view: OpenId, chosen: &NodeKey, offered: &ItemAction) -> El {
    let event = ViewEvent::ItemAction {
        action: offered.action.clone(),
        item: chosen.clone(),
    };
    let ink = crate::features::extension_view::tone(offered.tone);
    item(false)
        .key(format!("{KEY}-{}", offered.action))
        .role("menuitem")
        .label(offered.label.clone())
        .press_on_return()
        .children(
            offered
                .icon
                .map(|named| crate::features::extension_view::glyph(named).color(ink)),
        )
        .child(caption(&offered.label, INK).color(ink).truncate())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let input = ViewInput::Send(event.clone());
            s.home.extension_input(view, input, tx);
        })
}

fn panel(shown: &ShownMenu<'_>, height: f32) -> El {
    let id = shown.view;
    let choices = shown
        .offered
        .iter()
        .map(|offered| choice(id, shown.item, offered));
    let panel = menu_surface()
        .key(KEY)
        .role("menu")
        .label("Item actions")
        .focus_group()
        .on_escape(move |s: &mut State, tx: &mut Tx| close(s, id, tx))
        .hit()
        .min_w(MIN_WIDTH)
        .max_w(MAX_WIDTH)
        .max_h((height - 2. * EDGE).clamp(0., MAX_HEIGHT))
        .padding(SPACE_1_5)
        .scroll(ScrollSpec::default())
        .children(choices);
    match shown.spot {
        MenuSpot::At(x, y) => panel.anchored_rect([*x, *y, 0., 0.], Side::Bottom, Align::Start, 0.),
        MenuSpot::Under(button) => {
            panel.anchored(button.clone(), Side::Bottom, Align::End, SPACE_1)
        }
    }
    .anchored_margin(EDGE)
}

pub(in crate::shell) fn view(m: &Model, cx: &Cx<State>) -> Option<El> {
    let shown = m.extensions.item_menu()?;
    let id = shown.view;
    let backdrop = el()
        .key(BACKDROP)
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .on_press(move |s: &mut State, tx: &mut Tx| close(s, id, tx));
    Some(
        el().absolute(0., 0.)
            .w_full()
            .h_full()
            .child(backdrop)
            .child(panel(&shown, cx.window_size().1)),
    )
}
