use super::{ink, label, mono, Action, Model, Slot, Status, DIM, FG, RAISED};
use crate::State;
use krad_runtime::TerminalAction;
use rune::{
    col, row, Chord, ChordKey, ChordMod, El, Key, KeyEvent, KeyPlatform, ScrollSpec, TextEdit, Tx,
};
use std::sync::Arc;

fn shortcut(c: char, event: &KeyEvent, tx: &Tx) -> bool {
    let chord = Chord::new(ChordKey::Char(c)).with(ChordMod::Primary);
    if tx.key_platform() == KeyPlatform::Mac {
        chord.matches_tx(event, tx)
    } else {
        chord.with(ChordMod::Shift).matches_tx(event, tx)
    }
}

pub(crate) fn copy_output(mode: krad_domain::CopyMode, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !shortcut('c', event, tx) {
        return false;
    }
    let Some(selection) = tx.text_selection() else {
        return false;
    };
    if selection.truncated()
        || selection.texts().is_empty()
        || !selection.texts().iter().all(|line| {
            line.key.as_deref().is_some_and(|key| {
                key.starts_with("terminal-line-") || key.starts_with("split-line-")
            })
        })
    {
        return false;
    }
    if mode.copies_on_shortcut() {
        tx.copy(selection.text().to_owned());
    }
    true
}

pub(super) fn edit_shortcut(field: &TextEdit, event: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.key_platform() == KeyPlatform::Mac {
        return false;
    }
    if shortcut('v', event, tx) {
        tx.request_paste();
        return true;
    }
    if shortcut('c', event, tx) && !field.selected().is_empty() {
        tx.copy(field.selected().to_owned());
        return true;
    }
    false
}

pub(super) fn direct_shortcut(slot: Slot, model: &Model, event: &KeyEvent, tx: &mut Tx) -> bool {
    if shortcut('c', event, tx) {
        copy_output(model.copy_mode, event, tx);
        return true;
    }
    if !shortcut('v', event, tx) {
        return false;
    }
    if let Some(target) = model.target.clone().filter(|_| !tx.key_repeat()) {
        tx.read_clipboard(move |s: &mut State, content, tx| {
            if s.palette.open || s.home.menu_open() || !tx.focus_within(slot.input()) {
                return;
            }
            let terminal = slot.model(s);
            if terminal.target.as_ref() != Some(&target)
                || terminal.status != Status::Running
                || terminal.search.is_some()
            {
                return;
            }
            let text = content.text().replace("\r\n", "\n").replace('\r', "\n");
            let clean: String = text
                .chars()
                .filter(|c| !c.is_control() || matches!(c, '\t' | '\n'))
                .collect();
            if clean.is_empty() {
                return;
            }
            if clean.contains(['\n', '\t']) || clean != text {
                terminal.paste = Some(clean.split('\n').map(str::to_owned).collect());
                tx.focus(
                    slot.key("terminal-cancel-paste", "split-cancel-paste"),
                    true,
                );
            } else {
                send(terminal, clean);
            }
        });
    }
    true
}

fn send(model: &mut Model, text: String) {
    if model.input.as_ref().is_none_or(|input| {
        input
            .send(Action::Key(TerminalAction::Paste(text)))
            .is_err()
    }) {
        model.unavailable();
    }
}

fn finish(slot: Slot, s: &mut State, tx: &mut Tx, accept: bool) {
    let terminal = slot.model(s);
    if let Some(text) = terminal.paste.take() {
        if accept && terminal.status == Status::Running {
            send(terminal, text.join("\n"));
        }
        tx.focus(slot.input(), false);
    }
}

fn preview(slot: Slot, lines: &Arc<[String]>) -> El {
    const ROW: f32 = 18.;
    const HEIGHT: f32 = 90.;
    let lines = Arc::clone(lines);
    let prefix = slot.key("terminal-preview", "split-preview");
    col().h(HEIGHT).scroll(ScrollSpec::default()).child(
        col()
            .w_full()
            .growth(rune::GrowthSpec::default())
            .virtual_rows_version(lines.len())
            .virtual_rows(
                lines.len(),
                ROW,
                move |_: &State, index| format!("{prefix}-{index}").into(),
                move |_: &State, index| {
                    let mut line = lines[index].replace('\t', "⇥");
                    if index + 1 < lines.len() {
                        line.push('↵');
                    }
                    mono(line, 12., DIM).min_h(ROW).wrap()
                },
            ),
    )
}

pub(super) fn confirm(slot: Slot, lines: &Arc<[String]>) -> El {
    let button = |name, key| {
        row()
            .key(key)
            .role("button")
            .label(name)
            .focusable(true)
            .press_on_return()
            .h(28.)
            .px(10.)
            .center()
            .radius(6.)
            .fill(ink(RAISED))
            .hover_fill(crate::ui::theme::wash().alpha(0.14))
            .child(label(name, 12., FG))
    };
    col()
        .key(slot.key("terminal-paste-review", "split-paste-review"))
        .gap(6.)
        .padding(10.)
        .child(label("Paste into shell? This may run commands.", 12., FG).wrap())
        .child(preview(slot, lines))
        .child(
            row()
                .gap(6.)
                .child(
                    button(
                        "Cancel",
                        slot.key("terminal-cancel-paste", "split-cancel-paste"),
                    )
                    .on_press(move |s: &mut State, tx: &mut Tx| finish(slot, s, tx, false)),
                )
                .child(
                    button(
                        "Paste",
                        slot.key("terminal-accept-paste", "split-accept-paste"),
                    )
                    .on_press(move |s: &mut State, tx: &mut Tx| finish(slot, s, tx, true)),
                ),
        )
        .on_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            if event.key != Key::Escape {
                return false;
            }
            finish(slot, s, tx, false);
            true
        })
}
