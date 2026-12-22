use super::{
    button, col, el, inspector, label, row, select, wash, El, Part, ScrollSpec, State, Tx, Viewer,
    DIM, FG, SOFT,
};
use crate::ui::tokens::mono;
pub(super) fn view(part: &Part, v: &Viewer) -> El {
    let mut header = row().padding(10.).center_y().gap(5.).child(
        col()
            .min_w(0.)
            .grow(1.)
            .shrink()
            .child(label(&part.title, 13., FG).truncate())
            .child(label(format!("{} · ~{} tok", part.path, part.count), 11., DIM).truncate()),
    );
    for (name, glyph, to) in [
        ("Previous part", "‹", v.selected.checked_sub(1)),
        (
            "Next part",
            "›",
            (v.selected + 1 < v.entries.len()).then_some(v.selected + 1),
        ),
    ] {
        if let Some(i) = to {
            header = header.child(
                button(name)
                    .size(22., 22.)
                    .child(label(glyph, 16., SOFT))
                    .on_press(move |s: &mut State, tx: &mut Tx| select(s, i, tx)),
            );
        }
    }
    header = header.child(
        button("Copy context part")
            .px(6.)
            .child(label("Copy", 12., SOFT))
            .on_press(|s: &mut State, tx: &mut Tx| {
                if let Some(c) = inspector(s) {
                    if let Some(p) = c.viewer.as_ref().and_then(|v| v.part(&c.parts, v.selected)) {
                        tx.copy(p.text());
                    }
                }
            }),
    );
    col()
        .key("raw-preview")
        .min_w(0.)
        .grow(1.)
        .radius(8.)
        .fill(wash().alpha(0.05))
        .border(1., wash().alpha(0.08))
        .child(header)
        .child(el().h(1.).fill(wash().alpha(0.08)))
        .child(
            col()
                .key(format!("raw-text-{}", v.entries[v.selected].source))
                .padding(14.)
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(body(part, v.entries[v.selected].source)),
        )
}

fn body(part: &Part, index: usize) -> El {
    if part.blocks.len() < 2 {
        return mono(part.text(), 12., SOFT).wrap().selectable(true);
    }
    let key = move |i: usize| format!("raw-block-{index}-{i}");
    col()
        .key(format!("raw-blocks-{index}"))
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version((index, part.blocks.len()))
        .virtual_rows(
            part.blocks.len(),
            160.,
            move |_: &State, i| key(i).into(),
            move |s: &State, i| {
                let Some(part) = s
                    .home
                    .detail
                    .side
                    .context
                    .as_ref()
                    .and_then(|c| c.parts.list.get(index))
                else {
                    return el();
                };
                let Some(range) = part.blocks.get(i) else {
                    return el();
                };
                let text = &part.text()[range.clone()];
                mono(text.strip_suffix('\n').unwrap_or(text), 12., SOFT)
                    .key(key(i))
                    .w_full()
                    .wrap()
                    .selectable(true)
            },
        )
}
