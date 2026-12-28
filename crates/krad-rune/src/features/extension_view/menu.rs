use super::draw::glyph;
use super::{key_of, MenuSpot, OpenId, View, ViewInput};
use crate::ui::theme;
use crate::ui::tokens::MUTED;
use crate::ui::widgets::c;
use crate::State;
use krad_extensions::api::view::ItemAction;
use krad_extensions::api::{Icon, NodeKey};
use krad_palette::tokens::{ICON_BUTTON_SM, RADIUS_XS};
use rune::{row, El, HasPopup, PointerPress, Tx};

const MORE: &str = "More actions";
const BUTTON_WASH: f32 = 0.08;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct OpenMenu {
    pub(super) owner: NodeKey,
    pub(super) item: NodeKey,
    pub(super) spot: MenuSpot,
}

pub(crate) struct ShownMenu<'a> {
    pub(crate) view: OpenId,
    pub(crate) item: &'a NodeKey,
    pub(crate) spot: &'a MenuSpot,
    pub(crate) offered: &'a [ItemAction],
}

impl View {
    fn menu_actions(&self, owner: &NodeKey, item: &NodeKey) -> &[ItemAction] {
        let in_tree = self
            .trees
            .get(owner)
            .and_then(|tree| tree.rows.iter().find(|row| row.key == *item))
            .map(|row| row.menu.as_slice());
        let in_rows = || self.rows.get(owner)?.menu_of(item);
        in_tree.or_else(in_rows).unwrap_or_default()
    }

    pub(crate) fn menu(&self) -> Option<ShownMenu<'_>> {
        let open = self.menu.as_ref()?;
        let offered = self.menu_actions(&open.owner, &open.item);
        (!offered.is_empty()).then_some(ShownMenu {
            view: self.id,
            item: &open.item,
            spot: &open.spot,
            offered,
        })
    }
}

pub(super) fn icon_button(key: String, named: Icon, title: &str) -> El {
    row()
        .key(key)
        .role("button")
        .label(title.to_owned())
        .help(title.to_owned())
        .size(ICON_BUTTON_SM, ICON_BUTTON_SM)
        .center()
        .radius(RADIUS_XS)
        .focusable(true)
        .press_on_return()
        .hover_fill(theme::wash().alpha(BUTTON_WASH))
        .child(glyph(named).color(c(MUTED)))
}

pub(super) fn more(view: OpenId, owner: &NodeKey, item: &NodeKey) -> El {
    let key = format!("{}-{item}-more", key_of(view, owner));
    let (owner, item, button) = (owner.clone(), item.clone(), key.clone());
    icon_button(key, Icon::More, MORE)
        .has_popup(HasPopup::Menu)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let input = ViewInput::OpenMenu {
                owner: owner.clone(),
                item: item.clone(),
                spot: MenuSpot::Under(button.clone()),
            };
            s.home.extension_input(view, input, tx);
        })
}

pub(super) fn with_menu(shown: El, view: OpenId, owner: &NodeKey, item: &NodeKey) -> El {
    let (owner, item) = (owner.clone(), item.clone());
    shown.on_secondary_press(move |s: &mut State, press: PointerPress, tx: &mut Tx| {
        let input = ViewInput::OpenMenu {
            owner: owner.clone(),
            item: item.clone(),
            spot: MenuSpot::At(press.x, press.y),
        };
        s.home.extension_input(view, input, tx);
    })
}
