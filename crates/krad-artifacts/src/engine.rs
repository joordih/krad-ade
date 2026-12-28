use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::frame::Frame;
use crate::wire::{EngineMsg, HostMsg};

#[cfg(target_os = "macos")]
mod process;

pub const BUNDLE_NAME: &str = "Krad Artifact Engine.app";
const PROGRAM_IN_BUNDLE: &str = "Contents/MacOS/krad-artifact-engine";

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Artifacts are not available on this system yet")]
    Unsupported,
    #[error("The artifact engine could not start: {0}")]
    Start(io::Error),
    #[error("The artifact engine closed while it was starting")]
    Left,
    #[error("The artifact engine did not answer")]
    Silent,
    #[error("The artifact engine cannot send its frames (error {0})")]
    Frames(i32),
    #[error("The artifact engine is not running")]
    Stopped,
}

#[derive(Debug)]
pub enum Heard {
    Message(EngineMsg),
    Frame(Frame),
    Stopped,
}

#[must_use]
pub fn program_in(folder: &Path) -> PathBuf {
    folder.join(BUNDLE_NAME).join(PROGRAM_IN_BUNDLE)
}

pub struct Engine {
    outbox: Sender<HostMsg>,
    #[cfg(target_os = "macos")]
    frames: crate::mach::FrameListener,
}

impl fmt::Debug for Engine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Engine").finish_non_exhaustive()
    }
}

impl Engine {
    /// # Errors
    ///
    /// Fails when the engine has stopped.
    pub fn send(&self, message: HostMsg) -> Result<(), EngineError> {
        self.outbox.send(message).map_err(|_| EngineError::Stopped)
    }

    /// # Errors
    ///
    /// Always fails: this system has no engine yet.
    #[cfg(not(target_os = "macos"))]
    pub fn start(
        _program: &Path,
        _hear: impl Fn(Heard) + Send + Sync + 'static,
    ) -> Result<Self, EngineError> {
        Err(EngineError::Unsupported)
    }
}
