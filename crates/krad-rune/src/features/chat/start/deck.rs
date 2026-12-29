use super::{
    model_list, models,
    picker::{anchored, card, effort_card, listbox, Kind, GAP},
    Model,
};
use crate::{
    ui::tokens::{label, DIM, FG},
    State,
};
use krad_domain::{AgentPreset, ModelOffer, ModelPickerLayout};
use rune::{col, el, row, El};

const LIST_WIDTH: f32 = 340.;
const EFFORT_WIDTH: f32 = 312.;
const AGENT_SIZE: f32 = 32.;
const AGENT_GAP: f32 = 2.;
const NAME_TEXT: f32 = 13.;
const ON_ALPHA: f32 = 0.1;
const HOVER_ALPHA: f32 = 0.06;

pub(super) fn agent_key(index: usize) -> String {
    format!("start-agent-{index}")
}

pub(in crate::features::chat) fn chip(key: String, name: &str, is_on: bool) -> El {
    let wash = crate::ui::theme::wash();
    let mut chip = row()
        .key(key)
        .label(name.to_owned())
        .help(name.to_owned())
        .role("radio")
        .checked(is_on)
        .focusable(true)
        .press_on_return()
        .h(AGENT_SIZE)
        .min_w(AGENT_SIZE)
        .px(8.)
        .gap(6.)
        .center()
        .radius(6.)
        .hover_fill(wash.alpha(HOVER_ALPHA))
        .child(crate::ui::provider::mark(name));
    if is_on {
        chip = chip
            .fill(wash.alpha(ON_ALPHA))
            .child(label(name.to_owned(), NAME_TEXT, FG).nowrap());
    }
    chip
}

fn agent(model: &Model, index: usize, harness: AgentPreset) -> El {
    let chip = chip(
        agent_key(index),
        model.provider_name(harness),
        model.harness == harness,
    );
    if model.is_source(harness) {
        return chip.on_press(|s: &mut State| s.home.return_to_agent());
    }
    chip.on_press(move |s: &mut State| s.home.start_chat.browse_harness(harness))
}

pub(in crate::features::chat) fn rail(chips: impl Iterator<Item = El>) -> El {
    row()
        .role("radiogroup")
        .label("Agents")
        .gap(AGENT_GAP)
        .flex_wrap()
        .children(chips)
}

pub(in crate::features::chat) fn divider() -> El {
    el().w_full()
        .h(1.)
        .fill(crate::ui::theme::wash().alpha(ON_ALPHA))
}

fn list(model: &Model, offers: &[ModelOffer], active: usize, width: f32) -> El {
    let options = models::model_options(model.harness, offers);
    let (count, items) = model_list::items(model, &options, active);
    card(width)
        .gap(4.)
        .child(rail(
            model
                .providers()
                .enumerate()
                .map(|(index, harness)| agent(model, index, harness)),
        ))
        .child(divider())
        .child(label("Models", 12., DIM).px(10.).key("start-deck-heading"))
        .child(listbox(Kind::Model, count, items))
}

pub(super) fn view(
    model: &Model,
    offers: &[ModelOffer],
    layout: ModelPickerLayout,
    available: f32,
) -> Option<El> {
    let picker = model.picker.filter(|picker| picker.kind == Kind::Model)?;
    let levels = model.effort_levels(offers);
    let is_side = layout == ModelPickerLayout::Side && available >= LIST_WIDTH + GAP + EFFORT_WIDTH;
    let list = |width: f32| list(model, offers, picker.active, width.min(available));
    let sheet = if levels.is_empty() {
        col().child(list(LIST_WIDTH))
    } else if is_side {
        row()
            .gap(GAP)
            .items_end()
            .child(list(LIST_WIDTH))
            .child(effort_card(model, &levels, EFFORT_WIDTH))
    } else {
        col()
            .gap(GAP)
            .child(effort_card(model, &levels, available))
            .child(list(EFFORT_WIDTH))
    };
    Some(anchored(sheet, Kind::Model))
}
