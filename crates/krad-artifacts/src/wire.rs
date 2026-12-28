use serde::{Deserialize, Serialize};
use std::ops::BitOr;

pub const MAX_PAGE_LOADS: usize = 128;

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct TabId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FileRequest(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1);
    pub const CONTROL: Self = Self(2);
    pub const ALT: Self = Self(4);
    pub const COMMAND: Self = Self(8);

    #[must_use]
    pub const fn holds(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Modifiers {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Page,
    Popup,
}

const PAGE_LAYER: u64 = 0;
const POPUP_LAYER: u64 = 1;

impl From<Layer> for u64 {
    fn from(layer: Layer) -> Self {
        match layer {
            Layer::Page => PAGE_LAYER,
            Layer::Popup => POPUP_LAYER,
        }
    }
}

impl TryFrom<u64> for Layer {
    type Error = u64;

    fn try_from(layer: u64) -> Result<Self, Self::Error> {
        match layer {
            PAGE_LAYER => Ok(Self::Page),
            POPUP_LAYER => Ok(Self::Popup),
            other => Err(other),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    Primary,
    Middle,
    Secondary,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Press {
    Down,
    Up,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sight {
    Shown,
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedKey {
    Enter,
    Backspace,
    Delete,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyInput {
    Text(String),
    Named(NamedKey),
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Composition {
    Commit(String),
    Preedit(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditAction {
    Copy,
    Cut,
    Paste,
    SelectAll,
    Undo,
    Redo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageCursor {
    #[default]
    Arrow,
    Hand,
    Text,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ServedFile {
    pub mime: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostMsg {
    Hello {
        frames: String,
    },
    Open {
        tab: TabId,
        viewport: Viewport,
        entry: String,
    },
    Close {
        tab: TabId,
    },
    Resize {
        tab: TabId,
        viewport: Viewport,
    },
    Show {
        tab: TabId,
        sight: Sight,
    },
    PointerMove {
        tab: TabId,
        at: Point,
        modifiers: Modifiers,
    },
    PointerLeave {
        tab: TabId,
    },
    PointerButton {
        tab: TabId,
        at: Point,
        button: Button,
        press: Press,
        clicks: u32,
        modifiers: Modifiers,
    },
    Wheel {
        tab: TabId,
        at: Point,
        by: Point,
        modifiers: Modifiers,
    },
    Key {
        tab: TabId,
        press: Press,
        input: KeyInput,
        modifiers: Modifiers,
    },
    Compose {
        tab: TabId,
        composition: Composition,
    },
    Edit {
        tab: TabId,
        action: EditAction,
    },
    File {
        request: FileRequest,
        file: Option<ServedFile>,
    },
    Shutdown,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineMsg {
    Ready {
        chromium: i32,
    },
    Fetch {
        request: FileRequest,
        tab: TabId,
        path: String,
    },
    Loaded {
        tab: TabId,
    },
    Failed {
        tab: TabId,
        reason: String,
    },
    Cursor {
        tab: TabId,
        cursor: PageCursor,
    },
    Caret {
        tab: TabId,
        at: Area,
    },
    Popup {
        tab: TabId,
        area: Option<Area>,
    },
    Console {
        tab: TabId,
        text: String,
    },
    Blocked {
        tab: TabId,
        what: String,
    },
    Closed {
        tab: TabId,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_survives_the_frame_message() {
        for layer in [Layer::Page, Layer::Popup] {
            assert_eq!(Layer::try_from(u64::from(layer)), Ok(layer));
        }
        assert_eq!(Layer::try_from(7), Err(7));
    }

    #[test]
    fn a_message_is_one_line_even_with_line_breaks_in_a_file() -> Result<(), serde_json::Error> {
        let message = HostMsg::File {
            request: FileRequest(3),
            file: Some(ServedFile {
                mime: "text/html".to_owned(),
                text: "<p>\nñ</p>\r\n".to_owned(),
            }),
        };
        let line = serde_json::to_string(&message)?;
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<HostMsg>(&line)?, message);
        Ok(())
    }

    #[test]
    fn modifiers_combine() {
        let held = Modifiers::SHIFT | Modifiers::COMMAND;
        assert!(held.holds(Modifiers::SHIFT));
        assert!(held.holds(Modifiers::COMMAND));
        assert!(!held.holds(Modifiers::ALT));
    }
}
