use super::{document, filename, highlight::SourceLine, lens, minimap, Model};
use crate::{
    ui::widgets::{c, clipped_panel as panel, hair, label, space, strip, FAINT, MUTED, SUB, WHITE},
    ui::Load,
    State,
};
use krad_domain::Minimap;
use rune::{col, el, rich, row, El, Family, ScrollPos, Span, TextStyle, Tx};
use std::path::Path;

const SOURCE_LIST_KEY: &str = "source";
const BREADCRUMB_HEIGHT: f32 = 44.;
const GUTTER_WIDTH: f32 = 56.;
const GUTTER_PAD_RIGHT: f32 = 18.;
pub(super) const LENS_ROW_FILL: u32 = 0x4b_40_25_1f;
const CODE_PAD_RIGHT: f32 = 16.;
const CRUMB_PAD_X: f32 = 2.;
const CRUMB_RADIUS: f32 = 4.;
const LINE_HEIGHT: f32 = 22.;
const CODE_FONT_SIZE: f32 = 13.;

impl Model {
    pub(super) fn code_size(&self) -> f32 {
        self.font_size
            .map_or(CODE_FONT_SIZE, |size| f32::from(size.points()))
    }

    pub(super) fn line_height(&self) -> f32 {
        LINE_HEIGHT.max(self.code_size() * 1.5)
    }

    pub(super) fn code_style(&self) -> TextStyle {
        TextStyle::new(self.code_size(), 400.)
            .lh(self.line_height())
            .family(Family::Mono)
    }
}
fn crumb(index: usize, segment: &str, folder: &Path, last: bool) -> El {
    if last {
        return label(segment, 12.5, SUB);
    }
    let target = folder.to_path_buf();
    row()
        .key(format!("editor-crumb-{index}"))
        .label(segment)
        .role("button")
        .focusable(true)
        .center_y()
        .px(CRUMB_PAD_X)
        .radius(CRUMB_RADIUS)
        .hover_fill(hair())
        .on_press(move |s: &mut State| {
            s.home.editor.close_search();
            s.home.editor.reveal(&target, true);
        })
        .child(label(segment, 12.5, MUTED))
}

fn breadcrumb(m: &Model, path: &Path, edits: &crate::features::drafts::Model) -> El {
    let folders: Vec<&Path> = {
        let mut ancestors: Vec<&Path> = path
            .ancestors()
            .filter(|ancestor| !ancestor.as_os_str().is_empty())
            .collect();
        ancestors.reverse();
        ancestors
    };
    let last = folders.len().saturating_sub(1);
    let mut trail = strip(6.)
        .key("editor-breadcrumb-trail")
        .grow(1.)
        .min_w(0.)
        .shrink()
        .clip_rounded(0.);
    for (index, folder) in folders.iter().enumerate() {
        if index > 0 {
            trail = trail.child(label("/", 12.5, FAINT));
        }
        trail = trail.child(crumb(index, &filename(folder), folder, index == last));
    }
    strip(8.)
        .key("file-actions")
        .h(BREADCRUMB_HEIGHT)
        .px(18.)
        .child(super::history::buttons(m))
        .child(trail)
        .child(super::find::trigger())
        .child(edits.button(path))
}

pub(super) fn line_key(line: usize) -> String {
    format!("{SOURCE_LIST_KEY}/{}", line.saturating_sub(1))
}

fn code_line(s: &State, index: usize, gutter: f32) -> El {
    let m = &s.home.editor;
    let Load::Ready(lines) = &m.source else {
        return el();
    };
    let Some(line) = lines.get(index) else {
        return el();
    };
    let problem = m.problem_at(index);
    let matched = m.opened_match(index + 1);
    let tone = problem.map_or(if matched { WHITE } else { MUTED }, |problem| {
        lens::tone(problem.severity)
    });
    let mut item = source_row(m, line, index, tone, gutter, m.find_mark(index, &line.text));
    if let Some(problem) = problem {
        item = item
            .fill(c(LENS_ROW_FILL))
            .child(lens::annotation(m, m.ask, index, problem));
    } else if matched {
        item = item.fill(c(crate::ui::widgets::ACTIVE));
    }
    item.child(el().key("code-end").w(CODE_PAD_RIGHT))
}

pub(super) fn gutter_width(m: &Model, count: usize) -> f32 {
    let digits = count.max(1).ilog10() + 1;
    let sample = "8".repeat(usize::try_from(digits).unwrap_or(1));
    let width = rune::text::measure(&sample, &[], m.code_style(), None)
        .0
        .ceil();
    GUTTER_WIDTH.max(8. + width + GUTTER_PAD_RIGHT)
}

pub(super) fn source_row(
    m: &Model,
    line: &SourceLine,
    index: usize,
    number_tone: u32,
    gutter: f32,
    mark: Option<Span>,
) -> El {
    let mut spans: Vec<Span> = line
        .spans
        .iter()
        .map(|&(start, end, tone)| Span::new(start, end).color(crate::ui::theme::syntax(tone)))
        .collect();
    spans.extend(mark);
    let code_text = rich(line.text.clone(), spans)
        .key("line-text")
        .selectable(true)
        .font(m.code_style())
        .color(c(WHITE));
    row()
        .offset(0., crate::ui::text_scale::code_offset(m.code_size()))
        .h(m.line_height())
        .center_y()
        .child(
            row()
                .w(gutter)
                .pr(GUTTER_PAD_RIGHT)
                .center_y()
                .child(space())
                .child(
                    rune::text((index + 1).to_string())
                        .font(m.code_style())
                        .color(c(number_tone)),
                ),
        )
        .child(code_text)
}

fn source(m: &Model) -> El {
    let message = match &m.source {
        Load::Ready(lines) if !lines.is_empty() => {
            let gutter = gutter_width(m, lines.len());
            let scroll = format!("editor-lines-{}", m.selected.unwrap_or_default());
            let pane = m.viewed.clone();
            let line_height = m.line_height();
            let viewport = col()
                .grow(1.)
                .min_h(0.)
                .min_w(0.)
                .pt(document::PAD_TOP)
                .scroll_xy()
                .key(scroll.clone())
                .on_scroll_offset_state(move |_: &mut State, at: ScrollPos, tx: &mut Tx| {
                    pane.scrolled(at, line_height);
                    tx.live_only();
                })
                .child(
                    col()
                        .key(SOURCE_LIST_KEY)
                        .selection_group(true)
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows_version((lines.len(), m.font_size))
                        .virtual_rows(
                            lines.len(),
                            m.line_height(),
                            |_: &State, i| i.to_string().into(),
                            move |s: &State, i| code_line(s, i, gutter),
                        ),
                );
            let area = row()
                .key("editor-code-area")
                .grow(1.)
                .min_h(0.)
                .min_w(0.)
                .child(viewport);
            return match m.minimap {
                Minimap::Shown => area.child(minimap::view(
                    m,
                    minimap::Lines::Viewed(lines.clone()),
                    minimap::marks(m),
                    &m.viewed,
                    scroll,
                )),
                Minimap::Hidden => area,
            };
        }
        Load::Ready(_) => "Empty file",
        Load::Failed(message) => message,
        Load::Pending(_) => "Opening file…",
        Load::Idle if m.tabs.is_empty() => "Choose a file in the project tree",
        Load::Idle => "Choose a tab",
    };
    col()
        .key("editor-empty")
        .grow(1.)
        .min_h(0.)
        .center()
        .child(label(message, 13., MUTED))
}

pub(super) fn view(m: &Model, edits: &crate::features::drafts::Model) -> El {
    let mut card = panel().key("open-files").grow(1.).min_w(0.).min_h(0.);
    if let Some(path) = m.selected_path() {
        card = card.child(breadcrumb(m, path, edits));
        card = card.children(super::language_notice::view(m, path));
        if let Some(find) = &m.find {
            card = card.child(super::find::bar(find));
        }
    }
    let body = m
        .selected_path()
        .and_then(|path| document::view(m, path, edits))
        .unwrap_or_else(|| source(m));
    card.child(body)
}
