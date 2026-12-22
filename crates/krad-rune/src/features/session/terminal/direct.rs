use super::{Action, Slot, Status};
use crate::State;
use krad_runtime::{KeyModifiers, TerminalAction};
use rune::{Key, KeyEvent, Tx};

pub(super) fn input(slot: Slot, s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.palette.open
        || s.home.menu_open()
        || crate::shell::commands::reserves_terminal_key(event, tx)
    {
        return false;
    }
    let terminal = slot.model(s);
    if terminal.paste.is_some() || terminal.status != Status::Running || terminal.search.is_some() {
        return false;
    }
    if tx.key_platform() == rune::KeyPlatform::Mac
        && event.edit_command_on(tx.key_platform()) == Some('c')
    {
        return false;
    }
    if tx.key_platform() != rune::KeyPlatform::Mac && event.mods.ctrl && event.mods.shift {
        return super::clipboard::direct_shortcut(slot, terminal, event, tx);
    }
    if super::clipboard::direct_shortcut(slot, terminal, event, tx) {
        return true;
    }
    let Some(action) = translate(event) else {
        return false;
    };
    terminal.sync_grid(std::time::Duration::ZERO);
    if terminal
        .input
        .as_ref()
        .is_none_or(|input| input.send(action).is_err())
    {
        terminal.unavailable();
    }
    true
}

fn translate(event: &KeyEvent) -> Option<Action> {
    let mods = event.mods;
    if mods.logo || (mods.cmd && (!mods.ctrl || mods.shift)) {
        return None;
    }
    if event.key == Key::Tab {
        if mods.ctrl || mods.alt {
            return None;
        }
        return Some(Action::Write(if mods.shift {
            b"\x1b[Z".to_vec()
        } else {
            vec![b'\t']
        }));
    }
    let mut text = None;
    let key = match &event.key {
        Key::Text(value) => {
            if value.chars().any(char::is_control) {
                return None;
            }
            if value.chars().nth(1).is_some() && !mods.ctrl && !mods.alt {
                return Some(Action::Write(value.as_bytes().to_vec()));
            }
            text = Some(value.clone());
            if value == " " {
                "space".into()
            } else {
                value.clone()
            }
        }
        Key::Command(c) if mods.ctrl => c.to_string(),
        Key::Escape => "escape".into(),
        Key::Enter => "enter".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::Insert => "insert".into(),
        Key::PageUp => "pageup".into(),
        Key::PageDown => "pagedown".into(),
        Key::Function(n @ 1..=12) => format!("f{n}"),
        _ => return None,
    };
    Some(Action::Key(TerminalAction::Key {
        key,
        text,
        held: KeyModifiers {
            ctrl: mods.ctrl,
            alt: mods.alt,
            shift: mods.shift,
        },
    }))
}
