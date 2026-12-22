#![forbid(unsafe_code)]

pub(crate) const COMPANIONS_ENABLED: bool = false;

mod shell;
mod ui;

mod app;
mod features;
mod runtime;
mod scenes;
pub(crate) mod test_support;
pub use app::run;
#[cfg(test)]
pub(crate) use app::{on_key, poll, view, WINDOW};
pub(crate) use app::{Page, State, FONT_FAMILIES};

#[doc(hidden)]
pub mod testing {
    pub use crate::app::{on_key, Page, State};
    pub use crate::test_support::{press, scene, FRAME};
}
