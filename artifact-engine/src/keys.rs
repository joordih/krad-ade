use cef::{BrowserHost, ImplBrowserHost, KeyEvent, KeyEventType, sys};
use krad_artifacts::wire::{KeyInput, NamedKey, Press};

use crate::mac_app::with_synthetic_current_event;

const RETURN: u16 = 0x0D;
const TAB: u16 = 0x09;
const UTF16_UNITS: usize = 2;

struct KeyCodes {
    windows: i32,
    mac: i32,
    character: u16,
}

const fn codes(windows: i32, mac: i32, character: u16) -> KeyCodes {
    KeyCodes {
        windows,
        mac,
        character,
    }
}

const fn named_codes(key: NamedKey) -> KeyCodes {
    match key {
        NamedKey::Enter => codes(0x0D, 36, RETURN),
        NamedKey::Backspace => codes(0x08, 51, 0x007F),
        NamedKey::Delete => codes(0x2E, 117, 0xF728),
        NamedKey::Tab => codes(0x09, 48, TAB),
        NamedKey::Escape => codes(0x1B, 53, 0x001B),
        NamedKey::Left => codes(0x25, 123, 0xF702),
        NamedKey::Right => codes(0x27, 124, 0xF703),
        NamedKey::Down => codes(0x28, 125, 0xF701),
        NamedKey::Up => codes(0x26, 126, 0xF700),
        NamedKey::Home => codes(0x24, 115, 0xF729),
        NamedKey::End => codes(0x23, 119, 0xF72B),
        NamedKey::PageUp => codes(0x21, 116, 0xF72C),
        NamedKey::PageDown => codes(0x22, 121, 0xF72D),
    }
}

#[derive(Clone, Copy)]
struct Stroke {
    windows: i32,
    mac: i32,
    character: u16,
    unmodified: u16,
    modifiers: u32,
}

fn send(host: &BrowserHost, kind: sys::cef_key_event_type_t, stroke: Stroke) {
    let event = KeyEvent {
        type_: KeyEventType::from(kind),
        modifiers: stroke.modifiers,
        windows_key_code: stroke.windows,
        native_key_code: stroke.mac,
        character: stroke.character,
        unmodified_character: stroke.unmodified,
        ..Default::default()
    };
    with_synthetic_current_event(|| host.send_key_event(Some(&event)));
}

pub fn send_key(host: &BrowserHost, press: Press, input: &KeyInput, modifiers: u32) {
    match input {
        KeyInput::Text(text) => text
            .chars()
            .for_each(|character| send_character(host, press, character, modifiers)),
        KeyInput::Named(key) => send_named(host, press, *key, modifiers),
    }
}

fn send_named(host: &BrowserHost, press: Press, key: NamedKey, modifiers: u32) {
    let codes = named_codes(key);
    let stroke = Stroke {
        windows: codes.windows,
        mac: codes.mac,
        character: codes.character,
        unmodified: codes.character,
        modifiers,
    };
    match press {
        Press::Up => send(host, sys::cef_key_event_type_t::KEYEVENT_KEYUP, stroke),
        Press::Down => {
            send(host, sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN, stroke);
            if key == NamedKey::Enter {
                send(host, sys::cef_key_event_type_t::KEYEVENT_CHAR, stroke);
            }
        }
    }
}

fn send_character(host: &BrowserHost, press: Press, character: char, modifiers: u32) {
    let mut typed = [0; UTF16_UNITS];
    let units = character.encode_utf16(&mut typed);
    let mut plain = [0; UTF16_UNITS];
    let unmodified = character.to_ascii_lowercase().encode_utf16(&mut plain)[0];
    let stroke = Stroke {
        windows: windows_code(character),
        mac: mac_code(character),
        character: units[0],
        unmodified,
        modifiers,
    };
    if press == Press::Up {
        send(host, sys::cef_key_event_type_t::KEYEVENT_KEYUP, stroke);
        return;
    }
    send(host, sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN, stroke);
    let single = units.len() == 1;
    for unit in units {
        let typed = Stroke {
            character: *unit,
            unmodified: if single { unmodified } else { *unit },
            ..stroke
        };
        send(host, sys::cef_key_event_type_t::KEYEVENT_CHAR, typed);
    }
}

fn windows_code(character: char) -> i32 {
    match character {
        'a'..='z' | 'A'..='Z' => i32::from(character.to_ascii_uppercase() as u8),
        '0' | ')' => 0x30,
        '1' | '!' => 0x31,
        '2' | '@' => 0x32,
        '3' | '#' => 0x33,
        '4' | '$' => 0x34,
        '5' | '%' => 0x35,
        '6' | '^' => 0x36,
        '7' | '&' => 0x37,
        '8' | '*' => 0x38,
        '9' | '(' => 0x39,
        ' ' => 0x20,
        '-' | '_' => 0xBD,
        '=' | '+' => 0xBB,
        '[' | '{' => 0xDB,
        ']' | '}' => 0xDD,
        '\\' | '|' => 0xDC,
        ';' | ':' => 0xBA,
        '\'' | '"' => 0xDE,
        ',' | '<' => 0xBC,
        '.' | '>' => 0xBE,
        '/' | '?' => 0xBF,
        '`' | '~' => 0xC0,
        _ => 0,
    }
}

fn mac_code(character: char) -> i32 {
    match character.to_ascii_lowercase() {
        's' => 1,
        'd' => 2,
        'f' => 3,
        'h' => 4,
        'g' => 5,
        'z' => 6,
        'x' => 7,
        'c' => 8,
        'v' => 9,
        'b' => 11,
        'q' => 12,
        'w' => 13,
        'e' => 14,
        'r' => 15,
        'y' => 16,
        't' => 17,
        '1' | '!' => 18,
        '2' | '@' => 19,
        '3' | '#' => 20,
        '4' | '$' => 21,
        '6' | '^' => 22,
        '5' | '%' => 23,
        '=' | '+' => 24,
        '9' | '(' => 25,
        '7' | '&' => 26,
        '-' | '_' => 27,
        '8' | '*' => 28,
        '0' | ')' => 29,
        ']' | '}' => 30,
        'o' => 31,
        'u' => 32,
        '[' | '{' => 33,
        'i' => 34,
        'p' => 35,
        'l' => 37,
        'j' => 38,
        '\'' | '"' => 39,
        'k' => 40,
        ';' | ':' => 41,
        '\\' | '|' => 42,
        ',' | '<' => 43,
        '/' | '?' => 44,
        'n' => 45,
        'm' => 46,
        '.' | '>' => 47,
        ' ' => 49,
        '`' | '~' => 50,
        _ => 0,
    }
}
