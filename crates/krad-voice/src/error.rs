use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VoiceError {
    #[error("no microphone is available")]
    NoMicrophone,
    #[error("the microphone could not be opened: {0}")]
    Microphone(String),
    #[error("nothing was recorded")]
    Silent,
    #[error("the voice model could not be downloaded: {0}")]
    Download(#[from] ureq::Error),
    #[error("the voice model download was {received} bytes instead of {expected}")]
    Size { expected: u64, received: u64 },
    #[error("the voice model download is damaged")]
    Checksum,
    #[error("the voice model could not be stored: {0}")]
    Io(#[from] io::Error),
    #[error("the voice model could not transcribe: {0}")]
    Whisper(String),
}
