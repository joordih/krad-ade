use cef::{CefString, ImplBrowser, ImplBrowserHost, ImplFrame, MouseButtonType, MouseEvent, sys};
use krad_artifacts::wire::{Button, Composition, EditAction, HostMsg, Modifiers, Point, Press};

use super::Engine;
use crate::keys::send_key;
use crate::mac_app::with_synthetic_current_event;
use crate::tab::{Tab, whole};

const NO_RANGE: cef::Range = cef::Range {
    from: u32::MAX,
    to: u32::MAX,
};
const OUTSIDE: Point = Point { x: -1.0, y: -1.0 };

fn flags(modifiers: Modifiers) -> u32 {
    [
        (
            Modifiers::SHIFT,
            sys::cef_event_flags_t::EVENTFLAG_SHIFT_DOWN,
        ),
        (
            Modifiers::CONTROL,
            sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN,
        ),
        (Modifiers::ALT, sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN),
        (
            Modifiers::COMMAND,
            sys::cef_event_flags_t::EVENTFLAG_COMMAND_DOWN,
        ),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.holds(*modifier))
    .fold(0, |flags, (_, flag)| flags | flag.0)
}

fn pointer(at: Point, modifiers: Modifiers, held: u32) -> MouseEvent {
    MouseEvent {
        x: whole(at.x),
        y: whole(at.y),
        modifiers: flags(modifiers) | held,
    }
}

fn button_codes(button: Button) -> (MouseButtonType, u32) {
    let (kind, flag) = match button {
        Button::Primary => (
            sys::cef_mouse_button_type_t::MBT_LEFT,
            sys::cef_event_flags_t::EVENTFLAG_LEFT_MOUSE_BUTTON,
        ),
        Button::Middle => (
            sys::cef_mouse_button_type_t::MBT_MIDDLE,
            sys::cef_event_flags_t::EVENTFLAG_MIDDLE_MOUSE_BUTTON,
        ),
        Button::Secondary => (
            sys::cef_mouse_button_type_t::MBT_RIGHT,
            sys::cef_event_flags_t::EVENTFLAG_RIGHT_MOUSE_BUTTON,
        ),
    };
    (kind.into(), flag.0)
}

fn compose(tab: &Tab, composition: &Composition) {
    match composition {
        Composition::Commit(text) => {
            tab.host
                .ime_commit_text(Some(&CefString::from(text.as_str())), Some(&NO_RANGE), 0);
        }
        Composition::Preedit(text) if text.is_empty() => tab.host.ime_cancel_composition(),
        Composition::Preedit(text) => {
            let end = u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX);
            tab.host.ime_set_composition(
                Some(&CefString::from(text.as_str())),
                None,
                Some(&NO_RANGE),
                Some(&cef::Range { from: end, to: end }),
            );
        }
    }
}

fn edit(tab: &Tab, action: EditAction) {
    let Some(frame) = tab.browser.focused_frame() else {
        return;
    };
    match action {
        EditAction::Copy => frame.copy(),
        EditAction::Cut => frame.cut(),
        EditAction::Paste => frame.paste(),
        EditAction::SelectAll => frame.select_all(),
        EditAction::Undo => frame.undo(),
        EditAction::Redo => frame.redo(),
    }
}

impl Engine {
    pub(super) fn take_input(&mut self, message: HostMsg) {
        match message {
            HostMsg::PointerMove { tab, at, modifiers } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    let event = pointer(at, modifiers, tab.held);
                    with_synthetic_current_event(|| {
                        tab.host.send_mouse_move_event(Some(&event), 0);
                    });
                }
            }
            HostMsg::PointerLeave { tab } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    let event = pointer(OUTSIDE, Modifiers::NONE, tab.held);
                    with_synthetic_current_event(|| {
                        tab.host.send_mouse_move_event(Some(&event), 1);
                    });
                }
            }
            HostMsg::PointerButton {
                tab,
                at,
                button,
                press,
                clicks,
                modifiers,
            } => {
                let Some(tab) = self.tabs.get_mut(&tab) else {
                    return;
                };
                let (kind, flag) = button_codes(button);
                match press {
                    Press::Up => tab.held &= !flag,
                    Press::Down => {
                        tab.held |= flag;
                        tab.host.set_focus(1);
                    }
                }
                let event = pointer(at, modifiers, tab.held);
                let clicks = i32::try_from(clicks).unwrap_or(1);
                with_synthetic_current_event(|| {
                    tab.host.send_mouse_click_event(
                        Some(&event),
                        kind,
                        i32::from(press == Press::Up),
                        clicks,
                    );
                });
            }
            HostMsg::Wheel {
                tab,
                at,
                by,
                modifiers,
            } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    let event = pointer(at, modifiers, tab.held);
                    with_synthetic_current_event(|| {
                        tab.host
                            .send_mouse_wheel_event(Some(&event), whole(by.x), whole(by.y));
                    });
                }
            }
            HostMsg::Key {
                tab,
                press,
                input,
                modifiers,
            } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    send_key(&tab.host, press, &input, flags(modifiers));
                }
            }
            HostMsg::Compose { tab, composition } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    compose(tab, &composition);
                }
            }
            HostMsg::Edit { tab, action } => {
                if let Some(tab) = self.tabs.get(&tab) {
                    edit(tab, action);
                }
            }
            _ => {}
        }
    }
}
