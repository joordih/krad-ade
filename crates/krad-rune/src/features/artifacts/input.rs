use super::view::PAGE;
use crate::State;
use krad_artifacts::wire::{
    Button, Composition, EditAction, HostMsg, KeyInput, Modifiers, NamedKey, Point, Press,
};
use rune::{Drag, Ime, Key, KeyEvent, Mods, Phase, PointerButton, Tx};

pub(super) fn modifiers(held: Mods) -> Modifiers {
    [
        (held.shift, Modifiers::SHIFT),
        (held.ctrl, Modifiers::CONTROL),
        (held.alt, Modifiers::ALT),
        (held.cmd, Modifiers::COMMAND),
    ]
    .into_iter()
    .filter(|(is_held, _)| *is_held)
    .fold(Modifiers::NONE, |all, (_, one)| all | one)
}

const fn named(key: &Key) -> Option<NamedKey> {
    Some(match key {
        Key::Enter => NamedKey::Enter,
        Key::Backspace => NamedKey::Backspace,
        Key::Delete => NamedKey::Delete,
        Key::Left => NamedKey::Left,
        Key::Right => NamedKey::Right,
        Key::Up => NamedKey::Up,
        Key::Down => NamedKey::Down,
        Key::Home => NamedKey::Home,
        Key::End => NamedKey::End,
        Key::PageUp => NamedKey::PageUp,
        Key::PageDown => NamedKey::PageDown,
        Key::Escape => NamedKey::Escape,
        Key::Tab => NamedKey::Tab,
        _ => return None,
    })
}

const fn edit(command: char, shift: bool) -> Option<EditAction> {
    Some(match (command, shift) {
        ('c', false) => EditAction::Copy,
        ('x', false) => EditAction::Cut,
        ('v', false) => EditAction::Paste,
        ('a', false) => EditAction::SelectAll,
        ('z', false) => EditAction::Undo,
        ('z', true) => EditAction::Redo,
        _ => return None,
    })
}

pub(super) fn key(s: &mut State, event: &KeyEvent, press: Press) -> bool {
    let painter = &s.home.artifacts.painter;
    if let Key::Command(command) = event.key {
        let Some(action) = edit(command, event.mods.shift) else {
            return false;
        };
        if press == Press::Down {
            painter.tell(|tab| HostMsg::Edit { tab, action });
        }
        return true;
    }
    let input = match &event.key {
        Key::Text(text) => Some(KeyInput::Text(text.clone())),
        other => named(other).map(KeyInput::Named),
    };
    let Some(input) = input else {
        return false;
    };
    painter.tell(|tab| HostMsg::Key {
        tab,
        press,
        input,
        modifiers: modifiers(event.mods),
    });
    true
}

pub(super) fn drag(s: &mut State, drag: &mut Drag, tx: &mut Tx) {
    let modifiers = modifiers(tx.mods());
    let at = Point {
        x: drag.x,
        y: drag.y,
    };
    let button = match tx.button() {
        PointerButton::Middle => Button::Middle,
        PointerButton::Secondary => Button::Secondary,
        _ => Button::Primary,
    };
    let press = match drag.phase {
        Phase::Down => {
            tx.focus(PAGE, false);
            Press::Down
        }
        Phase::Up => Press::Up,
        Phase::Move => {
            let painter = &s.home.artifacts.painter;
            painter.tell(|tab| HostMsg::PointerMove { tab, at, modifiers });
            return;
        }
    };
    let clicks = drag.clicks;
    s.home.artifacts.painter.tell(|tab| HostMsg::PointerButton {
        tab,
        at,
        button,
        press,
        clicks,
        modifiers,
    });
}

pub(crate) fn compose(s: &mut State, ime: &Ime, tx: &mut Tx) -> bool {
    if tx.focused() != Some(PAGE) {
        return false;
    }
    let composition = match ime {
        Ime::Commit(text) => Composition::Commit(text.clone()),
        Ime::Preedit(text, ..) => Composition::Preedit(text.clone()),
        Ime::Select(_) | Ime::Enabled | Ime::Disabled => return false,
    };
    let painter = &s.home.artifacts.painter;
    painter.tell(|tab| HostMsg::Compose { tab, composition });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_editing_shortcuts_belong_to_the_page() {
        assert_eq!(edit('c', false), Some(EditAction::Copy));
        assert_eq!(edit('z', true), Some(EditAction::Redo));
        for (command, shift) in [('w', false), ('k', false), ('n', false), ('c', true)] {
            assert_eq!(edit(command, shift), None, "{command}");
        }
    }

    #[test]
    fn held_keys_travel_together() {
        let held = modifiers(Mods {
            shift: true,
            cmd: true,
            ..Mods::default()
        });
        assert_eq!(held, Modifiers::SHIFT | Modifiers::COMMAND);
    }
}
