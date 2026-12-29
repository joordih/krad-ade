use super::blocks::{Item, Marker};
use super::inline::{is_url, link, Inline};
use super::table::Table;
use super::{blocks, settled, Block};
use crate::ui::glyphs::{Glyph, Mark};
use crate::ui::{
    motion,
    syntax::highlight,
    theme::wash,
    tokens::{icon, ink, DIM, FG, SOFT},
};
use crate::State;
use rune::{col, el, rich, row, spacer, Align, El, GridTrack, TextStyle, Transition, Tx};

const TEXT_WEIGHT: f32 = 400.;
const HEADING_WEIGHT: f32 = 600.;
const BLOCK_GAP: f32 = 10.;
const ITEM_GAP: f32 = 4.;
const HEADING_TOP: f32 = 6.;
const HEADING_LEADING: f32 = 8.;
const HEADING_GROWTH: [f32; 3] = [4., 2., 1.];
const CODE_FILL: u32 = 0x12_1212;
const CODE_RADIUS: f32 = 8.;
const CODE_PAD: f32 = 12.;
const CODE_HEADER: f32 = 32.;
const PLAIN_CODE: &str = "text";
const LABEL_SIZE: f32 = 12.;
const HAIRLINE: f32 = 1.;
const HAIRLINE_ALPHA: f32 = 0.08;
const RULE_ALPHA: f32 = 0.14;
const QUOTE_BAR: f32 = 2.;
const QUOTE_ALPHA: f32 = 0.24;
const QUOTE_PAD: f32 = 12.;
const MARKER_WIDTH: f32 = 18.;
const DIGIT_WIDTH: f32 = 8.;
const CHECKBOX: f32 = 14.;
const CELL_X: f32 = 12.;
const CELL_Y: f32 = 7.;
const BULLET: &str = "•";
const CHECK: Mark = Mark::new(Glyph::Check, "m4 8.5 2.5 2.5L12 5.5");
const BLOCK_FADE: rune::Curve = motion::critical(motion::WORD_FADE);
const GONE: rune::Curve = rune::Curve::tween(0., rune::Easing::LINEAR);

#[derive(Clone, Copy)]
pub(crate) enum Copied {
    Code,
    Table,
}

pub(crate) type CopyControl<'a> = &'a dyn Fn(Copied, &str, String) -> El;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrival {
    Settled,
    Closed,
    Open,
}

#[derive(Clone)]
pub(crate) struct Look<'a> {
    pub(crate) key: String,
    pub(crate) size: f32,
    pub(crate) leading: f32,
    pub(crate) code_size: f32,
    pub(crate) scale: f32,
    pub(crate) ink: u32,
    pub(crate) arrival: Arrival,
    pub(crate) decorate: fn(El, &Inline) -> El,
    pub(crate) copy: Option<CopyControl<'a>>,
}

pub(crate) fn open_url(s: &mut State, target: &str, tx: &mut Tx) {
    if tx.open_url(target).is_err() {
        s.home.bridge.report(format!("Could not open {target}"));
    }
}

pub(crate) fn with_links(mut el: El, inline: &Inline) -> El {
    let mut is_linked = false;
    for (range, target) in inline.links.iter().filter(|(_, target)| is_url(target)) {
        el = el.link(link(range.clone(), target));
        is_linked = true;
    }
    if !is_linked {
        return el;
    }
    el.on_link(open_url)
}

impl Look<'_> {
    fn inside(&self, position: usize) -> Self {
        Self {
            key: format!("{}-{position}", self.key),
            ..self.clone()
        }
    }

    fn style(&self, size: f32, weight: f32, leading: f32) -> TextStyle {
        TextStyle::new(size * self.scale, weight).lh(leading * self.scale)
    }

    fn words(&self, source: &str, style: TextStyle, color: u32) -> El {
        let inline = Inline::parse(source, self.code_size * self.scale);
        let mut text = rich(inline.text.clone(), inline.spans.clone())
            .color(ink(color))
            .font(style)
            .wrap()
            .selectable(true);
        for range in &inline.strikes {
            text = text.strike(range.start, range.end, None);
        }
        if self.arrival != Arrival::Settled {
            text = text.reveal(motion::WORD_FADE);
        }
        (self.decorate)(text, &inline)
    }

    fn paragraph(&self, source: &str) -> El {
        self.words(
            source,
            self.style(self.size, TEXT_WEIGHT, self.leading),
            self.ink,
        )
        .w_full()
        .wrap_anywhere()
    }

    fn heading(&self, level: usize, title: &str, is_first: bool) -> El {
        let growth = HEADING_GROWTH.get(level - 1).copied().unwrap_or_default();
        let size = self.size + growth;
        let title = self
            .words(
                title,
                self.style(size, HEADING_WEIGHT, size + HEADING_LEADING),
                FG,
            )
            .w_full()
            .wrap_anywhere();
        if is_first {
            title
        } else {
            title.mt(HEADING_TOP)
        }
    }

    fn caption(&self, text: &str) -> El {
        rune::text(text.to_owned())
            .font(self.style(LABEL_SIZE, TEXT_WEIGHT, self.leading))
            .color(ink(DIM))
    }

    fn code(&self, language: &str, code: &str) -> El {
        let name = if language.is_empty() {
            PLAIN_CODE
        } else {
            language
        };
        let mut header = row()
            .h(CODE_HEADER)
            .pl(CODE_PAD)
            .pr(ITEM_GAP)
            .center_y()
            .child(self.caption(name))
            .child(spacer());
        if let Some(copy) = self.copy {
            header = header.child(copy(Copied::Code, &self.key, code.to_owned()));
        }
        let style = self.style(self.code_size, TEXT_WEIGHT, self.leading).mono();
        col()
            .w_full()
            .min_w(0.)
            .radius(CODE_RADIUS)
            .fill(ink(CODE_FILL))
            .border(HAIRLINE, wash().alpha(HAIRLINE_ALPHA))
            .child(header)
            .child(
                rich(code.to_owned(), highlight(language, code))
                    .font(style)
                    .color(ink(SOFT))
                    .w_full()
                    .px(CODE_PAD)
                    .pb(CODE_PAD)
                    .wrap_anywhere()
                    .selectable(true),
            )
    }

    fn marker(&self, marker: &Marker, width: f32) -> El {
        let place = row()
            .w(width * self.scale)
            .min_w(width * self.scale)
            .h(self.leading * self.scale)
            .center_y();
        match marker {
            Marker::Bullet => place.child(self.glyph(BULLET)),
            Marker::Number(number) => place.child(self.glyph(number)),
            Marker::Task { done } => {
                let mut mark = row()
                    .size(CHECKBOX, CHECKBOX)
                    .radius(4.)
                    .center()
                    .role("checkbox")
                    .label(if *done { "Done" } else { "To do" })
                    .border(HAIRLINE, wash().alpha(QUOTE_ALPHA));
                if *done {
                    mark = mark
                        .fill(wash().alpha(RULE_ALPHA))
                        .child(icon(CHECK, CHECKBOX, FG));
                }
                place.child(mark)
            }
        }
    }

    fn glyph(&self, glyph: &str) -> El {
        rune::text(glyph.to_owned())
            .font(self.style(self.size, TEXT_WEIGHT, self.leading))
            .color(ink(DIM))
    }

    fn list(&self, items: &[Item]) -> El {
        let digits = items
            .iter()
            .map(|item| match &item.marker {
                Marker::Number(number) => number.len(),
                Marker::Bullet | Marker::Task { .. } => 0,
            })
            .max()
            .unwrap_or_default();
        let digits = u8::try_from(digits).map_or(0., f32::from);
        let width = MARKER_WIDTH.max((digits + 1.) * DIGIT_WIDTH);
        col()
            .w_full()
            .min_w(0.)
            .gap(ITEM_GAP)
            .role("list")
            .children(items.iter().enumerate().map(|(position, item)| {
                row()
                    .key(format!("item-{position}"))
                    .role("listitem")
                    .w_full()
                    .min_w(0.)
                    .child(self.marker(&item.marker, width))
                    .child(
                        self.inside(position)
                            .stack(&item.blocks, ITEM_GAP)
                            .grow(1.)
                            .w(0.),
                    )
            }))
    }

    fn quote(&self, blocks: &[Block]) -> El {
        row()
            .w_full()
            .min_w(0.)
            .gap(QUOTE_PAD)
            .child(
                el().w(QUOTE_BAR)
                    .radius(QUOTE_BAR)
                    .fill(wash().alpha(QUOTE_ALPHA)),
            )
            .child(
                Self {
                    ink: SOFT,
                    ..self.clone()
                }
                .stack(blocks, BLOCK_GAP)
                .grow(1.)
                .w(0.),
            )
    }

    fn cell(&self, source: &str, align: Align, column: usize, is_header: bool) -> El {
        let (weight, color, role) = if is_header {
            (HEADING_WEIGHT, FG, "columnheader")
        } else {
            (TEXT_WEIGHT, self.ink, "cell")
        };
        let style = self.style(self.code_size, weight, self.leading);
        col()
            .role(role)
            .pl(if column == 0 { 0. } else { CELL_X })
            .pr(CELL_X)
            .py(CELL_Y)
            .border_sides([0., 0., HAIRLINE, 0.], wash().alpha(HAIRLINE_ALPHA))
            .child(self.words(source, style, color).w_full().align(align))
    }

    fn table(&self, table: &Table) -> El {
        let track = GridTrack::minmax(GridTrack::min_content(), GridTrack::auto());
        let columns = vec![track; table.aligns.len()];
        let rows = std::iter::once(&table.header).chain(&table.rows);
        let cells = rows.enumerate().flat_map(|(line, row)| {
            row.iter()
                .zip(&table.aligns)
                .enumerate()
                .map(move |(column, (source, align))| {
                    self.cell(source, *align, column, line == 0)
                        .key(format!("cell-{line}-{column}"))
                })
        });
        let grid = col()
            .role("table")
            .w_fit()
            .min_w_frac(1.)
            .grid_columns(&columns)
            .children(cells);
        let body = col()
            .w_full()
            .min_w(0.)
            .child(row().key("table-scroll").w_full().scroll_x().child(grid));
        let Some(copy) = self.copy else {
            return body;
        };
        body.child(
            row()
                .child(spacer())
                .child(copy(Copied::Table, &self.key, table.source())),
        )
    }

    fn block(&self, block: &Block, is_first: bool) -> (&'static str, El) {
        match block {
            Block::Text(text) => ("text", self.paragraph(text)),
            Block::Heading(level, title) => ("heading", self.heading(*level, title, is_first)),
            Block::Code { language, code } => ("code", self.code(language, code)),
            Block::List(items) => ("list", self.list(items)),
            Block::Quote(blocks) => ("quote", self.quote(blocks)),
            Block::Table(table) => ("table", self.table(table)),
            Block::Rule => (
                "rule",
                el().w_full().h(HAIRLINE).fill(wash().alpha(RULE_ALPHA)),
            ),
        }
    }

    fn stack(&self, blocks: &[Block], gap: f32) -> El {
        col()
            .min_w(0.)
            .gap(gap)
            .children(blocks.iter().enumerate().map(|(position, block)| {
                let inside = self.inside(position);
                let (kind, item) = inside.block(block, position == 0);
                let item = item.key(format!("{kind}-{}", inside.key));
                let fades_by_word = matches!(block, Block::Text(_) | Block::Heading(..));
                if self.arrival == Arrival::Settled || fades_by_word {
                    item
                } else {
                    item.transition(Transition::opacity())
                        .transition_motion(BLOCK_FADE, GONE)
                }
            }))
    }
}

pub(crate) fn body(source: &str, look: &Look<'_>) -> El {
    let parsed = if look.arrival == Arrival::Open {
        blocks(&settled(source))
    } else {
        blocks(source)
    };
    look.stack(&parsed, BLOCK_GAP).w_full()
}
