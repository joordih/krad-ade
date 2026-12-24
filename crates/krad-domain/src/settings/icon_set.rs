use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum IconSet {
    #[default]
    Krad,
    Lucide,
    Phosphor,
    Tabler,
    Fluent,
    Remix,
    Codicons,
    Hugeicons,
}

impl IconSet {
    pub const ALL: [Self; 8] = [
        Self::Krad,
        Self::Lucide,
        Self::Phosphor,
        Self::Tabler,
        Self::Fluent,
        Self::Remix,
        Self::Codicons,
        Self::Hugeicons,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Krad => "Krad",
            Self::Lucide => "Lucide",
            Self::Phosphor => "Phosphor",
            Self::Tabler => "Tabler",
            Self::Fluent => "Fluent",
            Self::Remix => "Remix",
            Self::Codicons => "Codicons",
            Self::Hugeicons => "Hugeicons",
        }
    }

    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
