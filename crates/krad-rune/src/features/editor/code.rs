use super::{filename, highlight::SourceLine, languages, lens, tabs::has_draft, Model};
use crate::{
    ui::widgets::{
        c, clipped_panel as panel, dot, font, hair, label, selection, space, strip, FAINT, MUTED,
        SUB, WHITE,
    },
    ui::Load,
    State,
};
use krad_domain::Minimap;
use rune::{col, el, icon, rich, row, El, Family, Icon, Key, KeyEvent, Span, TextStyle, Tx};
use std::path::Path;

const SOURCE_LIST_KEY: &str = "source";
const TAB_BAR_HEIGHT: f32 = 44.;
const TAB_WIDTH: f32 = 150.;
const TAB_HEIGHT: f32 = 30.;
const TAB_GAP: f32 = 2.;
const TAB_PAD_X: f32 = 8.;
const TAB_PILL_Y: f32 = 7.;
const CLOSE_BOX: f32 = 20.;
const CLOSE_ICON: f32 = 10.;
const BREADCRUMB_HEIGHT: f32 = 28.;
const GUTTER_WIDTH: f32 = 56.;
const GUTTER_PAD_RIGHT: f32 = 18.;
const LENS_ROW_FILL: u32 = 0x4b_40_25_1f;
const CODE_PAD_RIGHT: f32 = 16.;
const CRUMB_PAD_X: f32 = 2.;
const CRUMB_RADIUS: f32 = 4.;
const LINE_HEIGHT: f32 = 22.;
const CODE_FONT_SIZE: f32 = 13.;

impl Model {
    fn code_size(&self) -> f32 {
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
const MINIMAP_WIDTH: f32 = 84.;
const MINIMAP_PAD_X: f32 = 10.;
const MINIMAP_PAD_Y: f32 = 8.;
const MINIMAP_BAR_MAX: f32 = 64.;
const MINIMAP_BAR_HEIGHT: f32 = 2.;
const MINIMAP_BAR_GAP: f32 = 3.;
const MINIMAP_MAX_LINES: usize = 64;
const MINIMAP_OPACITY: f32 = 0.6;
const MINIMAP_MARK_RATIO: u8 = 40;

static CLOSE: Icon = Icon::svg(
    "live-editor-close",
    r#"<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m2.5 2.5 7 7m0-7-7 7"/></svg>"#,
);

pub(super) fn reveal_tab(index: usize, tx: &mut Tx) {
    tx.scroll_into_view_in("file-tabs", format!("editor-tab-slot-{index}"));
}

fn focus_tab(index: usize, tx: &mut Tx) {
    tx.focus(format!("editor-tab-{index}"), true);
    reveal_tab(index, tx);
}

fn tab_key(index: usize, count: usize, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods != rune::Mods::default() || count == 0 {
        return false;
    }
    let next = match event.key {
        Key::Left => (index + count - 1) % count,
        Key::Right => (index + 1) % count,
        Key::Home => 0,
        Key::End => count - 1,
        _ => return false,
    };
    focus_tab(next, tx);
    true
}

fn tabs(m: &Model, edits: &crate::features::drafts::Model) -> El {
    let mut inner = row()
        .center_y()
        .h(TAB_BAR_HEIGHT)
        .px(TAB_PAD_X)
        .gap(TAB_GAP);
    if let Some(selected) = m.selected {
        inner = inner.child(selection(
            "editor-tab-pill",
            selected,
            [TAB_PAD_X, TAB_PILL_Y],
            [TAB_WIDTH + TAB_GAP, 0.],
            [TAB_WIDTH, TAB_HEIGHT],
        ));
    }
    for (index, tab) in m.tabs.iter().enumerate() {
        let path = &tab.path;
        let active = m.selected == Some(index);
        let dirty = has_draft(edits, path);
        let preview = tab.preview && !dirty;
        let name = filename(path);
        let order = if active { 0 } else { -1 };
        let mut title = label(&name, 13., if active { WHITE } else { SUB });
        if preview {
            title = title.font(font(13., 400.).italic());
        }
        let mut trigger = strip(6.)
            .key(format!("editor-tab-{index}"))
            .label(if preview {
                format!("{name}, preview")
            } else {
                name.clone()
            })
            .role("tab")
            .checked(active)
            .press_on_return()
            .tab_index(order)
            .on_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
                tab_key(index, s.home.editor.tabs.len(), event, tx)
            })
            .focusable(true)
            .grow(1.)
            .min_w(0.)
            .h_full()
            .pl(10.)
            .pr(4.)
            .on_press(move |s: &mut State| s.home.editor.press_tab(index));
        if let Some((ext, tone)) = languages::badge(path) {
            trigger = trigger.child(crate::ui::widgets::tab_extension(&ext, tone, preview));
        }
        trigger = trigger.child(title.grow(1.).min_w(0.).shrink().truncate());
        if dirty {
            trigger = trigger.child(dot(SUB).key(format!("editor-tab-dirty-{index}")));
        }
        let close = row()
            .key(format!("editor-tab-close-{index}"))
            .label(if dirty {
                "Close tab, draft kept"
            } else {
                "Close tab"
            })
            .role("button")
            .focusable(true)
            .tab_index(order)
            .size(CLOSE_BOX, CLOSE_BOX)
            .mr(4.)
            .center()
            .radius(4.)
            .hover_fill(hair())
            .child(icon(&CLOSE, CLOSE_ICON).color(c(MUTED)))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.editor.close_tab(index);
                if active {
                    if let Some(selected) = s.home.editor.selected {
                        focus_tab(selected, tx);
                    }
                }
            });
        let mut slot = strip(0.)
            .key(format!("editor-tab-slot-{index}"))
            .size(TAB_WIDTH, TAB_HEIGHT)
            .radius(6.)
            .child(trigger)
            .child(close);
        if !active {
            slot = slot.hover_fill(hair());
        }
        inner = inner.child(slot);
    }
    row()
        .key("file-tabs")
        .role("tablist")
        .label("Open files")
        .h(TAB_BAR_HEIGHT)
        .min_w(0.)
        .scroll_x()
        .child(inner)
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
            .child(lens::annotation(s, index, problem));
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

fn minimap(lines: &[SourceLine], model: &Model) -> El {
    let problems = model.selected_problems();
    let sample_count = lines.len().min(MINIMAP_MAX_LINES);
    let mut map = col()
        .key("editor-minimap")
        .w(MINIMAP_WIDTH)
        .px(MINIMAP_PAD_X)
        .py(MINIMAP_PAD_Y)
        .gap(MINIMAP_BAR_GAP)
        .opacity(MINIMAP_OPACITY)
        .clip_rounded(0.);
    for slot in 0..sample_count {
        let start = slot * lines.len() / sample_count;
        let end = (slot + 1) * lines.len() / sample_count;
        let Some(line) = lines.get(start) else {
            continue;
        };
        let tone = model
            .worst_problem(problems, start..end)
            .map(|p| lens::tone(p.severity));
        let ratio = if tone.is_some() {
            line.bar_ratio.max(MINIMAP_MARK_RATIO)
        } else {
            line.bar_ratio
        };
        if ratio == 0 {
            map = map.child(el().h(MINIMAP_BAR_HEIGHT).w(0.));
            continue;
        }
        let width = (f32::from(ratio) / 100.) * MINIMAP_BAR_MAX;
        let mut bar = el()
            .h(MINIMAP_BAR_HEIGHT)
            .w(width)
            .radius(1.)
            .fill(c(tone.unwrap_or(line.bar_color)));
        if tone.is_some() {
            bar = bar.key(format!("editor-minimap-mark-{slot}"));
        }
        map = map.child(bar);
    }
    map
}

fn source(m: &Model) -> El {
    let message = match &m.source {
        Load::Ready(lines) if !lines.is_empty() => {
            let gutter = gutter_width(m, lines.len());
            let viewport = col()
                .grow(1.)
                .min_h(0.)
                .min_w(0.)
                .pt(6.)
                .scroll_xy()
                .key(format!("editor-lines-{}", m.selected.unwrap_or_default()))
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
                Minimap::Shown => area.child(minimap(lines, m)),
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
    let mut card = panel()
        .key("open-files")
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .child(tabs(m, edits));
    if let Some(path) = m.selected_path() {
        card = card.child(breadcrumb(m, path, edits));
        if let Some(find) = &m.find {
            card = card.child(super::find::bar(find));
        }
    }
    let body = m
        .selected_path()
        .and_then(|path| edits.styled_editor(path, m.code_style()))
        .map_or_else(
            || source(m),
            |editor| {
                col()
                    .key("editor-draft-frame")
                    .grow(1.)
                    .min_w(0.)
                    .min_h(0.)
                    .child(editor)
            },
        );
    card.child(body)
}
