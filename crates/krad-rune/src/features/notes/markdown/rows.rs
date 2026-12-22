use super::{
    c, col, el, font, highlight_code, line, row, text, Block, El, Family, Markup, Model, BODY,
    CODE, FG, H1_LEADING, H1_SIZE, H2_LEADING, H2_SIZE, H3_LEADING, H3_SIZE, INSET, LEADING,
    SELECTED, SUB, TEXT,
};

fn framed(item: El, first: bool, last: bool) -> El {
    let top = if first { 8. } else { 0. };
    let bottom = if last { 8. } else { 0. };
    item.corners([top, top, bottom, bottom]).border_sides(
        [f32::from(first), 1., f32::from(last), 1.],
        crate::ui::theme::wash().alpha(0.08),
    )
}

fn table_band(cells: &[Markup], model: &Model, header: bool) -> El {
    let mut band = row().w_full().py(8.).px(10.).gap(12.);
    let (weight, ink) = if header {
        band = band.fill(c(SELECTED));
        (600., FG)
    } else {
        (400., BODY)
    };
    for cell in cells {
        band = band.child(
            col()
                .w(0.)
                .min_w(0.)
                .grow(1.)
                .child(cell.inline(model).render(CODE, weight, 22., ink)),
        );
    }
    band
}

impl Block {
    pub(in crate::features::notes) fn row_count(&self) -> usize {
        match self {
            Self::Table(rows) => rows.len(),
            Self::Code { chunks, .. } => chunks.len().max(1),
            Self::Quote(paragraphs) => paragraphs.len().max(1),
            _ => 1,
        }
    }

    pub(in crate::features::notes) fn render_row(&self, model: &Model, offset: usize) -> El {
        let first = offset == 0;
        let last = offset + 1 == self.row_count();
        match self {
            Self::Heading(title, level, _) => {
                let (size, lh, top) = match level {
                    1 => (H1_SIZE, H1_LEADING, 10.),
                    2 => (H2_SIZE, H2_LEADING, 8.),
                    _ => (H3_SIZE, H3_LEADING, 6.),
                };
                title.inline(model).render(size, 600., lh, FG).mt(top)
            }
            Self::Image(image) => image.view(model),
            Self::Text(value) => value.inline(model).render(TEXT, 400., LEADING, BODY),
            Self::Quote(paragraphs) => {
                let content = paragraphs
                    .get(offset)
                    .map(|p| p.inline(model).render(TEXT, 400., LEADING, SUB));
                row()
                    .gap(12.)
                    .child(el().w(1.).fill(crate::ui::theme::wash().alpha(0.2)))
                    .child(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .shrink()
                            .pt(if first { 0. } else { 8. })
                            .children(content),
                    )
            }
            Self::Table(rows) => {
                let band = table_band(&rows[offset], model, first);
                if first {
                    framed(band, true, last)
                } else {
                    framed(col().w_full().child(line()).child(band), false, last)
                }
            }
            Self::Rule => line(),
            Self::Code { lang, chunks } => {
                let mut part = col()
                    .px(15.)
                    .fill(c(INSET))
                    .pt(if first { 13. } else { 0. })
                    .pb(if last { 13. } else { 0. });
                if let Some(code) = chunks.get(offset) {
                    part = part.child(
                        text(code.clone())
                            .spans(highlight_code(code, lang))
                            .color(c(SUB))
                            .font(font(CODE, 400.).family(Family::Mono).lh(21.))
                            .offset(0., crate::ui::text_scale::code_block_offset())
                            .w_full()
                            .wrap_anywhere(),
                    );
                }
                framed(part, first, last)
            }
        }
    }
}
