use super::style::{tone, words};
use super::{key_of, OpenId, View};
use crate::ui::markdown::{self, with_links, Arrival, Look};
use crate::ui::tokens::{BODY, MUTED};
use crate::ui::widgets::label;
use crate::State;
use krad_extensions::api::view::{
    Detail, Element, Font, Node, StreamLine, TextSize, TextStyle, Wrap,
};
use krad_extensions::api::NodeKey;
use krad_palette::tokens::{SPACE_0_5, SPACE_1_5, SPACE_3, TEXT_SM, TEXT_XS};
use rune::{col, row, El, GrowthSpec, ScrollSpec};

const LABEL_WIDTH: f32 = 120.;
const STREAM_LINE: f32 = 18.;
const STREAM_HEIGHT: f32 = 120.;
const READING_LEADING: f32 = 20.;

pub(super) fn details(entries: &[Detail]) -> El {
    let entry = |(position, entry): (usize, &Detail)| {
        let style = TextStyle {
            wrap: Wrap::Wrap,
            ..entry.style
        };
        row()
            .key(format!("entry-{position}"))
            .w_full()
            .items_baseline()
            .gap(SPACE_3)
            .child(label(&entry.label, TEXT_SM, MUTED).w(LABEL_WIDTH).wrap())
            .child(
                words(&entry.value, style)
                    .w(0.)
                    .grow(1.)
                    .min_w(0.)
                    .wrap_anywhere()
                    .selectable(true),
            )
    };
    col()
        .w_full()
        .gap(SPACE_1_5)
        .children(entries.iter().enumerate().map(entry))
}

pub(super) fn markdown(key: String, source: &str) -> El {
    let look = Look {
        key,
        size: TEXT_SM,
        leading: READING_LEADING,
        code_size: TEXT_XS,
        scale: 1.,
        ink: BODY,
        arrival: Arrival::Settled,
        decorate: with_links,
        copy: None,
    };
    markdown::body(source, &look)
}

fn line(shown: &StreamLine) -> El {
    let style = TextStyle {
        size: TextSize::Xs,
        font: Font::Mono,
        wrap: Wrap::Wrap,
        ..TextStyle::default()
    };
    words(&shown.text, style)
        .color(tone(shown.tone))
        .w_full()
        .min_h(STREAM_LINE)
        .py(SPACE_0_5 / 2.)
        .wrap_anywhere()
        .selectable(true)
}

fn stream_line(view: &View, node: &NodeKey, index: usize) -> Option<El> {
    match &view.node(node)?.element {
        Element::Stream { lines, .. } => lines.get(index).map(line),
        _ => None,
    }
}

impl View {
    pub(super) fn stream(&self, node: &Node, lines: &[StreamLine]) -> El {
        let (id, key): (OpenId, NodeKey) = (self.id, node.key.clone());
        col()
            .w_full()
            .flex_basis(0.)
            .grow(1.)
            .min_h(STREAM_HEIGHT)
            .scroll(ScrollSpec::stick_bottom())
            .child(
                col()
                    .key(format!("{}-lines", key_of(id, &node.key)))
                    .w_full()
                    .growth(GrowthSpec::default())
                    .virtual_rows_version(self.revision)
                    .virtual_rows(
                        lines.len(),
                        STREAM_LINE,
                        |_: &State, index| index.to_string().into(),
                        move |s: &State, index| {
                            s.home
                                .extension_view(id)
                                .and_then(|view| stream_line(view, &key, index))
                                .unwrap_or_else(row)
                        },
                    ),
            )
    }
}
