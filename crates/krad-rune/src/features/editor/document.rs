use super::{
    code::gutter_width,
    lens, minimap,
    sheet::{length, scroll_key, Pane, Sheet},
    Model,
};
use crate::{
    features::drafts,
    ui::{
        theme::wash,
        widgets::{c, ACTIVE, MUTED, SUB, WHITE},
    },
    State,
};
use krad_domain::Minimap;
use rune::{col, el, row, El, ScrollPos, Span, Tx};
use std::{fmt::Write, ops::Range, path::Path, rc::Rc};

pub(super) const PAD_TOP: f32 = 6.;
const NUMBER_PAD: f32 = 18.;
const CARET_LINE_OPACITY: f32 = 0.05;
const ANNOTATION_ROOM: f32 = 280.;
const TAB: &str = "    ";

struct Look {
    gutter: f32,
    line_height: f32,
    selected: bool,
}

fn numbers(m: &Model, sheet: &Sheet, lines: Range<usize>, caret: Option<usize>, look: &Look) -> El {
    let digits = sheet.count().to_string().len();
    let mut text = String::new();
    let mut spans = Vec::new();
    for index in lines.clone() {
        if index > lines.start {
            text.push('\n');
        }
        let start = text.len();
        let _ = write!(text, "{:>digits$}", index + 1);
        let tone = m
            .problem_at(index)
            .filter(|_| look.selected)
            .map(|problem| lens::tone(problem.severity))
            .or_else(|| (caret == Some(index)).then_some(SUB));
        if let Some(tone) = tone {
            spans.push(Span::new(start, text.len()).color(c(tone)));
        }
    }
    row()
        .key("editor-line-numbers")
        .absolute(0., length(lines.start, look.line_height))
        .w(look.gutter)
        .pr(NUMBER_PAD)
        .child(el().grow(1.))
        .child(
            rune::rich(text, spans)
                .font(m.code_style())
                .color(c(MUTED))
                .a11y_hidden(),
        )
}

fn stripe(index: usize, look: &Look) -> El {
    el().absolute(0., length(index, look.line_height))
        .w_full()
        .h(look.line_height)
}

fn line_width(m: &Model, sheet: &Sheet, index: usize) -> f32 {
    let text = sheet.line(index).replace('\t', TAB);
    rune::text::measure(&text, &[], m.code_style(), None).0
}

fn page(m: &Model, shown: &drafts::Document<'_>, selected: bool, field: El) -> El {
    let sheet = &shown.lines.sheet;
    let count = sheet.count();
    let look = Look {
        gutter: gutter_width(m, count),
        line_height: m.line_height(),
        selected,
    };
    let window = shown.lines.pane.window(look.line_height, count);
    let edit = shown.edit;
    let caret = (edit.focused && edit.selected().is_empty()).then(|| sheet.line_at(edit.focus));
    let mut page = row().key("editor-document").grow(1.).items_stretch();
    if let Some(line) = caret {
        page = page.child(
            stripe(line, &look)
                .key("editor-caret-line")
                .fill(wash().alpha(CARET_LINE_OPACITY)),
        );
    }
    let mut notes = Vec::new();
    let mut reach = 0_f32;
    for index in window.clone() {
        if let Some(problem) = m.problem_at(index).filter(|_| look.selected) {
            page = page.child(stripe(index, &look).fill(c(super::code::LENS_ROW_FILL)));
            let x = look.gutter + line_width(m, sheet, index);
            reach = reach.max(x + ANNOTATION_ROOM);
            notes.push(
                lens::annotation(m, m.ask, index, problem)
                    .absolute(x, length(index, look.line_height))
                    .h(look.line_height),
            );
        } else if look.selected && m.opened_match(index + 1) {
            page = page.child(stripe(index, &look).fill(c(ACTIVE)));
        }
    }
    let offset = crate::ui::text_scale::code_offset(m.code_size());
    page.min_w(reach)
        .min_h_frac(1.)
        .child(numbers(m, sheet, window.clone(), caret, &look).offset(0., offset))
        .child(el().w(look.gutter))
        .child(
            field
                .nowrap()
                .spans(sheet.spans(window))
                .color(c(WHITE))
                .offset(0., offset)
                .grow(1.),
        )
        .children(notes)
}

fn viewport(m: &Model, path: &Path, pane: &Rc<Pane>, content: El) -> El {
    let key = scroll_key(path);
    let line_height = m.line_height();
    let followed = pane.clone();
    let returning = pane.at().map(|at| at.offset);
    let place = key.clone();
    col()
        .key(key)
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .pt(PAD_TOP)
        .scroll_xy()
        .on_mount(move |_: &mut State, tx: &mut Tx| {
            if let Some([x, y]) = returning {
                tx.scroll_to_instant(place.clone(), x, y);
            }
        })
        .on_scroll_offset_state(move |_: &mut State, at: ScrollPos, tx: &mut Tx| {
            if !followed.scrolled(at, line_height) {
                tx.live_only();
            }
        })
        .child(content)
}

fn frame() -> El {
    col().key("editor-draft-frame").grow(1.).min_w(0.).min_h(0.)
}

pub(super) fn view(m: &Model, path: &Path, edits: &drafts::Model) -> Option<El> {
    if let Some(waiting) = edits.waiting(path) {
        return Some(frame().child(waiting));
    }
    let shown = edits.document(path)?;
    let field = edits.code_field(path, m.code_style())?;
    let pane = &shown.lines.pane;
    let selected = m.selected_path() == Some(path);
    let area = row()
        .key("editor-code-area")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .child(viewport(m, path, pane, page(m, &shown, selected, field)));
    let area = match m.minimap {
        Minimap::Shown => area.child(minimap::view(
            m,
            minimap::Lines::Edited(shown.lines.sheet.clone()),
            if selected {
                minimap::marks(m)
            } else {
                Vec::new()
            },
            pane,
            scroll_key(path),
        )),
        Minimap::Hidden => area,
    };
    Some(frame().children(edits.notice(path)).child(area))
}
