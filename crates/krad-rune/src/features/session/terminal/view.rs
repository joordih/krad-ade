use super::{
    clipboard, direct, find, grid, Model, Status, CYAN, GREEN, LINE_HEIGHT, PROMPT_SCAN_LIMIT, RED,
    START_KEY, TERM_FONT, YELLOW,
};
use crate::{
    ui::tokens::{ink, label, DIM, FG, PANEL, RAISED},
    State,
};
use rune::{col, rich, row, El, ScrollSpec, Span, TextStyle, Tx};
use std::sync::Arc;

fn starts_with_tag(text: &str, tag: &str) -> bool {
    text.len() >= tag.len()
        && text.is_char_boundary(tag.len())
        && text[..tag.len()].eq_ignore_ascii_case(tag)
        && matches!(
            text.as_bytes().get(tag.len()),
            None | Some(b':' | b'[' | b' ')
        )
}

fn prompt_spans(line: &str) -> Option<Vec<Span>> {
    if let Some(git_pos) = line.find("git:(") {
        let mut spans = Vec::new();
        if git_pos > 0 {
            spans.push(Span::new(0, git_pos).color(ink(CYAN)));
        }
        let branch_start = git_pos + 5;
        spans.push(Span::new(git_pos, branch_start).color(ink(DIM)));
        if let Some(close_rel) = line[branch_start..].find(')') {
            let branch_end = branch_start + close_rel;
            if branch_start < branch_end {
                spans.push(Span::new(branch_start, branch_end).color(ink(CYAN)));
            }
            spans.push(Span::new(branch_end, branch_end + 1).color(ink(DIM)));
            let after = branch_end + 1;
            let trimmed = line[after..].trim_start();
            let sym_pos = line.len() - trimmed.len();
            if matches!(line.as_bytes().get(sym_pos), Some(b'>' | b'$' | b'%')) {
                spans.push(Span::new(sym_pos, sym_pos + 1).color(ink(GREEN)));
            }
        }
        return Some(spans);
    }
    if line.starts_with("~/") || line.starts_with('/') {
        for marker in [" > ", " $ ", " % "] {
            if let Some(pos) = line.find(marker).filter(|&pos| pos < PROMPT_SCAN_LIMIT) {
                return Some(vec![
                    Span::new(0, pos).color(ink(CYAN)),
                    Span::new(pos + 1, pos + 2).color(ink(GREEN)),
                ]);
            }
        }
        if line.len() <= PROMPT_SCAN_LIMIT {
            for suffix in [" >", " $", " %"] {
                if let Some(prefix) = line.strip_suffix(suffix) {
                    return Some(vec![
                        Span::new(0, prefix.len()).color(ink(CYAN)),
                        Span::new(line.len() - 1, line.len()).color(ink(GREEN)),
                    ]);
                }
            }
        }
    }
    None
}

pub(super) fn color_line(line: &str) -> Vec<Span> {
    if line.is_empty() {
        return Vec::new();
    }
    if let Some(spans) = prompt_spans(line) {
        return spans;
    }
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    for prefix in [
        "Compiling ",
        "Finished ",
        "Checking ",
        "Running ",
        "Fresh ",
        "Updating ",
        "Downloading ",
        "Doc-tests ",
    ] {
        if trimmed.starts_with(prefix) {
            return vec![Span::new(lead, lead + prefix.len() - 1).color(ink(GREEN))];
        }
    }
    if trimmed.starts_with("test result: ok.") {
        return vec![Span::new(lead, lead + "test result: ok.".len()).color(ink(GREEN))];
    }
    if trimmed.starts_with("test result: FAILED.") {
        return vec![Span::new(lead, lead + "test result: FAILED.".len()).color(ink(RED))];
    }
    if line.ends_with(" ... ok") {
        return vec![Span::new(line.len() - 2, line.len()).color(ink(GREEN))];
    }
    if line.ends_with(" ... FAILED") {
        return vec![Span::new(line.len() - 6, line.len()).color(ink(RED))];
    }
    if starts_with_tag(trimmed, "error")
        || starts_with_tag(trimmed, "fatal")
        || trimmed.starts_with("panicked at")
    {
        return vec![Span::new(0, line.len()).color(ink(RED))];
    }
    if starts_with_tag(trimmed, "warning") || starts_with_tag(trimmed, "warn") {
        return vec![Span::new(0, line.len()).color(ink(YELLOW))];
    }
    Vec::new()
}

fn output_body(model: &Model, lines: &Arc<[String]>, has_terminal: bool, scale: f32) -> El {
    let slot = model.slot;
    if lines.is_empty() {
        let (message, color) = if has_terminal {
            match &model.status {
                Status::Connecting => ("Starting shell…", DIM),
                Status::Running => ("Shell ready", DIM),
                Status::Error(error) => (error.as_str(), RED),
                Status::Idle => ("No saved terminal history", DIM),
            }
        } else {
            ("No terminal in this session", DIM)
        };
        return col()
            .key("terminal-empty")
            .grow(1.)
            .min_h(0.)
            .center()
            .child(label(message, TERM_FONT, color).px(16.).wrap());
    }
    let selected = model.search.as_ref().and_then(find::Search::selected);
    let output = col()
        .key(slot.output())
        .grow(1.)
        .min_h(0.)
        .px(grid::HORIZONTAL)
        .py(grid::VERTICAL)
        .scroll(if selected.is_some() {
            ScrollSpec::default()
        } else {
            ScrollSpec::stick_bottom()
        });
    let cursor = model
        .cursor
        .filter(|_| model.status == Status::Running && model.search.is_none())
        .map(|(row, col)| (row, model.grid.x(col)));
    let family = family(model);
    let lines = Arc::clone(lines);
    output.child(
        col()
            .w_full()
            .key("terminal-rows")
            .selection_group(true)
            .on_selection_change(move |s: &mut State, change, tx| {
                tx.live_only();
                if !change.dragging() && slot.model(s).copy_mode.copies_on_select() {
                    if let Some(selected) = change
                        .selection()
                        .filter(|v| !v.truncated() && !v.text().is_empty())
                    {
                        tx.copy(selected.text().to_owned());
                    }
                }
            })
            .growth(rune::GrowthSpec::default())
            .virtual_rows_version((lines.len(), scale.to_bits(), family))
            .virtual_rows(
                lines.len(),
                LINE_HEIGHT * scale,
                move |_: &State, index| slot.line(index).into(),
                move |_: &State, index| {
                    let line = output_line(&lines[index], scale, family);
                    if let Some((_, x)) = cursor.filter(|(row, _)| *row == index) {
                        return col().w_full().child(line).child(
                            rune::el()
                                .key(slot.key("terminal-caret", "split-caret"))
                                .absolute(x, 2. * scale)
                                .size(2. * scale, (LINE_HEIGHT - 4.) * scale)
                                .fill(ink(FG)),
                        );
                    }
                    if selected == Some(index) {
                        line.fill(ink(YELLOW).alpha(0.20))
                    } else {
                        line
                    }
                },
            ),
    )
}

fn family(model: &Model) -> rune::Family {
    model
        .font
        .family
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .and_then(|name| rune::Family::try_intern(&format!("{name}, {}", crate::FONT_FAMILIES.1)))
        .unwrap_or(rune::Family::Named(crate::FONT_FAMILIES.1))
}

fn terminal_font(scale: f32, family: rune::Family) -> TextStyle {
    TextStyle::new(TERM_FONT * scale, 400.)
        .family(family)
        .lh(LINE_HEIGHT * scale)
}

fn output_line(value: &str, scale: f32, family: rune::Family) -> El {
    rich(value, color_line(value))
        .font(terminal_font(scale, family))
        .color(ink(FG))
        .min_h(LINE_HEIGHT * scale)
        .w_full()
        .wrap()
        .selectable(true)
}

pub(crate) fn editor_view(model: &Model, pane: Option<&crate::runtime::profile::Pane>) -> El {
    if pane.is_some_and(|p| model.can_start(p.id)) {
        return mounted(super::Offer::Ready.editor_view(), model.slot);
    }
    view(model, pane)
}

pub(crate) fn view(model: &Model, pane: Option<&crate::runtime::profile::Pane>) -> El {
    if model
        .target
        .as_ref()
        .is_some_and(|target| Some(target.key.terminal) != pane.map(|p| p.id))
    {
        let blank = Model {
            slot: model.slot,
            ..Model::default()
        };
        return scaled_view(&blank, None, 1.);
    }
    scaled_view(
        model,
        pane.map(|p| &p.lines),
        pane.map_or(1., |p| p.text_scale.as_f32()),
    )
}

pub(super) fn scaled_view(model: &Model, fallback_lines: Option<&Arc<[String]>>, scale: f32) -> El {
    let slot = model.slot;
    let scale = scale
        * model
            .font
            .size
            .map_or(1., |size| f32::from(size.points()) / TERM_FONT);
    let has_terminal = fallback_lines.is_some();
    let lines = if model.lines.is_empty() && model.status != Status::Running {
        fallback_lines.unwrap_or(&model.lines)
    } else {
        &model.lines
    };
    let lines = model
        .search
        .as_ref()
        .and_then(find::Search::snapshot)
        .unwrap_or(lines);
    let surface = input_surface(model, lines, has_terminal, scale);
    let mut panel = col()
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .fill(ink(PANEL))
        .child(surface);

    if !lines.is_empty() {
        if let Status::Error(error) = &model.status {
            panel = panel.child(
                row()
                    .px(16.)
                    .py(6.)
                    .child(label(error, 12., RED).wrap().selectable(true)),
            );
        }
    }
    if let Some(search) = &model.search {
        panel = panel.child(find::bar(search));
    } else if let Some(text) = &model.paste {
        panel = panel.child(clipboard::confirm(slot, text));
    } else if has_terminal && model.input.is_some() && model.status == Status::Idle {
        panel = panel.child(
            row().px(16.).py(8.).child(
                row()
                    .key(slot.key(START_KEY, "split-start"))
                    .label("Open terminal")
                    .role("button")
                    .focusable(true)
                    .h(26.)
                    .px(10.)
                    .radius(6.)
                    .center()
                    .fill(ink(RAISED))
                    .hover_fill(crate::ui::theme::wash().alpha(0.1))
                    .child(label("Open terminal", 12.5, FG))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        slot.model(s).start_shell();
                        tx.focus(slot.input(), false);
                    }),
            ),
        );
    }
    mounted(panel, slot)
}

fn mounted(panel: El, slot: super::Slot) -> El {
    panel
        .on_mount(move |s: &mut State, tx: &mut Tx| {
            *slot.views(s) += 1;
            tx.request_poll();
        })
        .on_unmount(move |s: &mut State, _: &mut Tx| {
            let count = slot.views(s);
            *count = count.saturating_sub(1);
            if *count == 0 {
                slot.model(s).search = None;
            }
        })
}

fn input_surface(model: &Model, lines: &Arc<[String]>, has_terminal: bool, scale: f32) -> El {
    let slot = model.slot;
    let mut surface = col()
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .on_layout_tx(move |s: &mut State, b, tx| grid::viewport(slot, s, b, tx))
        .child(output_body(model, lines, has_terminal, scale));
    if has_terminal && model.input.is_some() {
        surface = surface
            .key(slot.input())
            .label("Terminal")
            .focusable(true)
            .on_mount(move |s: &mut State, tx: &mut Tx| {
                let terminal = slot.model(s);
                if let Some(id) = terminal.focus_agent.take() {
                    if terminal.attached(id) && !s.home.menu_open() && !s.palette.open {
                        tx.focus(slot.input(), false);
                    }
                }
            })
            .on_press(move |_: &mut State, tx: &mut Tx| tx.focus(slot.input(), false))
            .on_key(move |s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| {
                direct::input(slot, s, event, tx)
            });
        if model.status == Status::Running {
            surface = surface.child(
                rune::text(grid::SAMPLE)
                    .absolute(0., 0.)
                    .key(slot.key("terminal-running", "split-running"))
                    .font(terminal_font(scale, family(model)))
                    .color(ink(FG).alpha(0.))
                    .on_layout_tx(move |s: &mut State, b, tx| grid::prompt(slot, s, b, tx))
                    .on_unmount(move |s: &mut State, tx: &mut Tx| grid::clear_prompt(slot, s, tx)),
            );
        }
    }
    surface
}

#[cfg(test)]
#[path = "../../../../tests/flows/terminal_view.rs"]
mod tests;
