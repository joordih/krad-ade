use super::{
    models::{self, Row},
    picker::{check, option, shell, Kind},
    ModelOption,
};
use crate::{
    ui::tokens::{label, mono, DIM, FG, SOFT},
    State,
};
use krad_domain::ModelId;
use rune::{col, spacer, El, Tx};

const DEFAULT_ROW: &str = "Default";
const DEFAULT_DETAIL: &str = "The harness's own choice";
const CUSTOM_ROW: &str = "Custom model ID…";

fn model_row(
    model: &super::Model,
    custom: Option<&ModelId>,
    offered: Option<&ModelOption>,
    row: Row<'_>,
    (index, count, active): (usize, usize, usize),
) -> El {
    let kind = Kind::Model;
    match row {
        Row::GatewaySettings => {
            let title = "Manage Gateway models…";
            option(kind, index, count, title.to_owned(), false, index == active)
                .child(label(title, 14., SOFT))
                .on_press(|s: &mut State| s.home.gateway_settings())
        }
        Row::Default => {
            let selected = model.choice.is_none();
            option(
                kind,
                index,
                count,
                DEFAULT_ROW.to_owned(),
                selected,
                index == active,
            )
            .description_static(DEFAULT_DETAIL)
            .gap(10.)
            .child(label(DEFAULT_ROW, 14., if selected { FG } else { SOFT }))
            .child(
                label(DEFAULT_DETAIL, 12., DIM)
                    .min_w(0.)
                    .shrink()
                    .truncate_fade(),
            )
            .child(spacer())
            .children(check(selected))
            .on_press(|s: &mut State, tx: &mut Tx| s.home.start_chat.choose_default(tx))
        }
        Row::Offer(entry) => {
            let selected = offered == Some(entry);
            let id = entry.id.clone();
            let name = format!("{} / {}", entry.provider, entry.name);
            let mut item = option(kind, index, count, name, selected, index == active)
                .gap(10.)
                .child(crate::ui::provider::mark(&entry.provider))
                .child(
                    label(entry.name.clone(), 14., if selected { FG } else { SOFT })
                        .min_w(0.)
                        .shrink()
                        .truncate_fade(),
                )
                .child(spacer())
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home.start_chat.choose_model(&id, tx);
                });
            if !entry.context.is_empty() {
                item = item.child(mono(entry.context, 12., DIM));
            }
            item.children(check(selected))
        }
        Row::Custom => {
            let selected = custom.is_some();
            let mut item = option(
                kind,
                index,
                count,
                CUSTOM_ROW.to_owned(),
                selected,
                index == active,
            )
            .gap(10.)
            .child(label(CUSTOM_ROW, 14., if selected { FG } else { SOFT }))
            .child(spacer());
            if let Some(id) = custom {
                item = item.child(
                    mono(id.as_str().to_owned(), 12., DIM)
                        .min_w(0.)
                        .shrink()
                        .truncate_fade(),
                );
            }
            item.children(check(selected))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home.start_chat.edit_custom(index, tx);
                })
        }
    }
}

pub(super) fn items(model: &super::Model, options: &[ModelOption], active: usize) -> (usize, El) {
    let rows = models::rows(model.harness, options);
    let offered = model
        .choice
        .as_ref()
        .and_then(|choice| models::offered(choice, options));
    let custom = model.choice.as_ref().filter(|_| offered.is_none());
    let count = rows.len();
    let items = rows
        .into_iter()
        .enumerate()
        .fold(col(), |items, (index, row)| {
            items.child(model_row(
                model,
                custom,
                offered,
                row,
                (index, count, active),
            ))
        });
    (count, items)
}

pub(super) fn view(model: &super::Model, options: &[ModelOption], active: usize, width: f32) -> El {
    let (count, items) = items(model, options, active);
    shell(Kind::Model, count, items, width)
}
