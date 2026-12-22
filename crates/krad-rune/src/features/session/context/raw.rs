use super::{
    button, charts, col, color, el, fraction, label, row, spacer, tokens, wash, El, Inspector,
    Load, Model, ScrollSpec, State, Tx, DIM, FG, SOFT,
};

pub(super) const OPEN: &str = "Raw context";
const CLOSE_RAW: &str = "Close raw context";
mod distribution;
mod export;
pub(super) use export::{download, Export};
mod parts;
mod preview;
use parts::Part;
pub(super) use parts::Parts;
#[derive(Default, Clone, Copy, PartialEq)]
enum Filter {
    #[default]
    All,
    System,
    Tools,
    Messages,
}
struct Entry {
    source: usize,
    row: usize,
    offset: u64,
    kind: usize,
}
#[derive(Default)]
pub(super) struct Viewer {
    filter: Filter,
    entries: Vec<Entry>,
    selected: usize,
    total: u64,
    rows: Vec<ListRow>,
    tools: u64,
}
enum ListRow {
    Heading(&'static str, usize, u64),
    Part(usize),
}
impl Viewer {
    fn new(filter: Filter, parts: &Parts) -> Self {
        let mut v = Self {
            filter,
            ..Self::default()
        };
        for (section, name) in [(Filter::Tools, "Tools"), (Filter::Messages, "Messages")] {
            if filter != Filter::All && filter != section {
                continue;
            }
            let start = v.total;
            let first = v.entries.len();
            for (i, p) in parts.list.iter().enumerate() {
                if (p.kind == 2) == (section == Filter::Tools) {
                    v.entries.push(Entry {
                        source: i,
                        row: v.rows.len() + 1 + (v.entries.len() - first),
                        offset: v.total,
                        kind: p.kind,
                    });
                    v.total += p.count;
                }
            }
            if section == Filter::Tools {
                v.tools = v.total - start;
            }
            if v.entries.len() > first {
                v.rows.push(ListRow::Heading(
                    name,
                    v.entries.len() - first,
                    v.total - start,
                ));
                v.rows.extend((first..v.entries.len()).map(ListRow::Part));
            }
        }
        v
    }
    fn reveal(&self, tx: &mut Tx) {
        if let Some(entry) = self.entries.get(self.selected) {
            tx.scroll_center_unless_visible_in_instant(
                format!("raw-list-{}", self.filter as u8),
                format!("raw-row-{}", entry.row),
            );
        }
    }

    fn filtered(&self, filter: Filter, parts: &Parts) -> Self {
        let mut next = Self::new(filter, parts);
        if let Some(previous) = self.entries.get(self.selected) {
            if let Some(i) = next
                .entries
                .iter()
                .position(|e| e.source == previous.source)
            {
                next.selected = i;
            }
        }
        next
    }

    fn part<'a>(&self, parts: &'a Parts, i: usize) -> Option<&'a Part> {
        parts.list.get(self.entries.get(i)?.source)
    }
}
fn inspector(s: &mut State) -> Option<&mut Inspector> {
    s.home.detail.side.context.as_mut()
}
fn show(c: &mut Inspector, kind: Option<usize>) {
    let filter = match kind {
        Some(2) => Filter::Tools,
        Some(_) => Filter::Messages,
        None => Filter::All,
    };
    let mut viewer = Viewer::new(filter, &c.parts);
    viewer.selected = viewer
        .entries
        .iter()
        .enumerate()
        .filter(|(_, i)| kind.is_none_or(|k| c.parts.list[i.source].kind == k))
        .max_by_key(|(_, i)| c.parts.list[i.source].count)
        .map_or(0, |(index, _)| index);
    c.viewer = Some(viewer);
}
pub(super) fn show_all(c: &mut Inspector) {
    show(c, None);
}
pub(super) fn category(kind: usize) -> impl Fn(&mut State, &mut Tx) {
    move |s, tx| {
        if let Some(c) = inspector(s) {
            show(c, Some(kind));
            tx.focus(CLOSE_RAW, true);
        }
    }
}
pub(super) fn open(s: &mut State, tx: &mut Tx) {
    if let Some(c) = inspector(s) {
        show_all(c);
        tx.focus(CLOSE_RAW, true);
    }
}
fn close(s: &mut State, tx: &mut Tx) {
    s.home.detail.close_raw();
    tx.focus(OPEN, true);
}
impl Model {
    pub(crate) fn close_raw(&mut self) -> bool {
        self.side
            .context
            .as_mut()
            .and_then(|c| c.viewer.take())
            .is_some()
    }
    pub(crate) fn raw_context(&self, (w, h): (f32, f32)) -> Option<El> {
        let c = self.side.context.as_ref()?;
        let v = c.viewer.as_ref()?;
        let width = (w - 32.).clamp(0., 820.);
        let height = (h * 0.8).min(660.);
        let mut content = col()
            .key("raw-dialog")
            .role("dialog")
            .label("Raw context")
            .size(width, height)
            .padding(18.)
            .gap(12.)
            .radius(12.)
            .fill(color(crate::ui::SURFACE))
            .border(1., wash().alpha(0.1))
            .modal(true, |s: &mut State| {
                s.home.detail.close_raw();
            })
            .child(
                row()
                    .center_y()
                    .child(label("Raw context", 16., FG))
                    .child(spacer())
                    .children(download(c, Some(v)))
                    .child(
                        button(CLOSE_RAW)
                            .size(24., 24.)
                            .child(crate::ui::tokens::close_icon(16., DIM))
                            .on_press(close),
                    ),
            )
            .child(filters(v, width))
            .children(c.export.status());
        if let Some(part) = v.part(&c.parts, v.selected) {
            let narrow = width < 540.;
            let list = col()
                .key(format!("raw-list-{}", v.filter as u8))
                .on_mount(|s: &mut State, tx: &mut Tx| {
                    if let Some(viewer) = inspector(s).and_then(|c| c.viewer.as_ref()) {
                        viewer.reveal(tx);
                    }
                })
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .key("raw-rows")
                        .w_full()
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows_version(v.rows.len())
                        .virtual_rows(
                            v.rows.len(),
                            31.,
                            |_: &State, i| format!("raw-row-{i}").into(),
                            part_row,
                        ),
                );
            let panes = if narrow {
                col().child(list.h(100.))
            } else {
                row().child(list.w(width * 0.31))
            };
            content = content
                .child(distribution::view(v, part, (width - 38.).max(0.)))
                .child(
                    panes
                        .min_h(0.)
                        .grow(1.)
                        .gap(14.)
                        .child(preview::view(part, v)),
                );
        } else {
            content = content.child(
                label(
                    if v.filter == Filter::System {
                        "The provider did not share its system prompt."
                    } else {
                        "Nothing to show in this section."
                    },
                    13.,
                    DIM,
                )
                .wrap(),
            );
        }
        Some(
            el().key("raw-overlay")
                .absolute(0., 0.)
                .size(w, h)
                .center()
                .fill(rune::Color::BLACK.alpha(0.62))
                .child(content),
        )
    }
}

fn filters(v: &Viewer, width: f32) -> El {
    let mut tabs = row().center_y().gap(2.);
    for (filter, name) in [
        (Filter::All, "All"),
        (Filter::System, "System"),
        (Filter::Tools, "Tools"),
        (Filter::Messages, "Messages"),
    ] {
        let active = v.filter == filter;
        tabs = tabs.child(
            button(name)
                .h(25.)
                .px(6.)
                .fill(wash().alpha(if active { 0.09 } else { 0. }))
                .child(label(name, 12., if active { FG } else { DIM }))
                .on_press(move |s: &mut State| {
                    if let Some(c) = inspector(s) {
                        if let Some(viewer) = &mut c.viewer {
                            if viewer.filter != filter {
                                *viewer = viewer.filtered(filter, &c.parts);
                            }
                        }
                    }
                }),
        );
    }
    if width > 500. {
        tabs = tabs.child(spacer()).child(label(
            format!("{} parts · ~{} tok", v.entries.len(), tokens(v.total)),
            12.,
            DIM,
        ));
    }
    tabs
}
fn part_row(s: &State, index: usize) -> El {
    let Some(c) = &s.home.detail.side.context else {
        return el();
    };
    let Some(v) = &c.viewer else {
        return el();
    };
    let i = match v.rows.get(index) {
        Some(ListRow::Heading(name, entries, count)) => {
            return row()
                .key(format!("raw-row-{index}"))
                .center_y()
                .h(31.)
                .px(7.)
                .child(label(format!("{name}  {entries}"), 11., DIM))
                .child(spacer())
                .child(label(tokens(*count), 11., DIM))
        }
        Some(ListRow::Part(pos)) => *pos,
        None => return el(),
    };
    let Some(part) = v.part(&c.parts, i) else {
        return el();
    };
    let selected = v.selected == i;
    button("Select context part")
        .key(format!("raw-row-{index}"))
        .label(&part.title)
        .focus_selected(selected)
        .press_on_return()
        .h(31.)
        .px(7.)
        .gap(6.)
        .fill(wash().alpha(if selected { 0.09 } else { 0. }))
        .child(
            el().size(5., 5.)
                .radius(1.)
                .fill(color(charts::tint(part.kind))),
        )
        .child(
            label(&part.title, 12., if selected { FG } else { SOFT })
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .child(label(tokens(part.count), 11., DIM))
        .on_press(move |s: &mut State, tx: &mut Tx| select(s, i, tx))
}
fn select(s: &mut State, i: usize, tx: &mut Tx) {
    if let Some(v) = inspector(s).and_then(|c| c.viewer.as_mut()) {
        if i < v.entries.len() {
            v.selected = i;
            v.reveal(tx);
        }
    }
}
impl Inspector {
    pub(super) fn poll_parts(&mut self, tx: &mut Tx) -> bool {
        if self.export.choosing() || (self.viewer.is_some() && !self.parts.list.is_empty()) {
            return false;
        }
        if !self.pending.poll(tx) {
            return false;
        }
        if let Load::Ready(parts) = std::mem::take(&mut self.pending) {
            self.parts = parts.into();
            refresh(self);
        }
        true
    }
}

fn refresh(c: &mut Inspector) {
    match c.viewer.as_ref().map(|viewer| viewer.filter) {
        Some(Filter::All) => show_all(c),
        Some(filter) => c.viewer = Some(Viewer::new(filter, &c.parts)),
        None => {}
    }
}

#[cfg(test)]
mod tests;
