use std::path::Path;
use std::thread;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::audio::Audio;
use crate::error::VoiceError;

const DETECT_LANGUAGE: &str = "auto";
const MOST_THREADS: usize = 8;
const UNREADABLE_PATH: &str = "the model path is not valid UTF-8";

pub struct Transcriber {
    context: WhisperContext,
}

impl std::fmt::Debug for Transcriber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transcriber").finish_non_exhaustive()
    }
}

fn whisper(error: impl std::fmt::Display) -> VoiceError {
    VoiceError::Whisper(error.to_string())
}

fn threads() -> i32 {
    let available = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    i32::try_from(available.min(MOST_THREADS)).unwrap_or(1)
}

impl Transcriber {
    /// # Errors
    ///
    /// [`VoiceError`] when the model file cannot be read as a Whisper model.
    #[tracing::instrument(skip_all)]
    pub fn load(model: &Path) -> Result<Self, VoiceError> {
        whisper_rs::install_logging_hooks();
        let path = model
            .to_str()
            .ok_or_else(|| VoiceError::Whisper(UNREADABLE_PATH.to_owned()))?;
        let context = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .map_err(whisper)?;
        tracing::info!("voice model loaded");
        Ok(Self { context })
    }

    /// # Errors
    ///
    /// [`VoiceError`] when Whisper fails to run on the audio.
    #[tracing::instrument(skip_all, fields(seconds = audio.seconds()))]
    pub fn transcribe(&self, audio: &Audio) -> Result<String, VoiceError> {
        let mut state = self.context.create_state().map_err(whisper)?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(DETECT_LANGUAGE));
        params.set_n_threads(threads());
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        state.full(params, &audio.samples).map_err(whisper)?;
        let text: String = (0..state.full_n_segments())
            .filter_map(|segment| state.get_segment(segment))
            .map(|segment| segment.to_string())
            .collect();
        Ok(text.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ensure_model;
    use krad_domain::VoiceModel;

    const MODELS_VAR: &str = "KRAD_VOICE_LIVE_MODELS";
    const WAV_VAR: &str = "KRAD_VOICE_LIVE_WAV";
    const WAV_HEADER: usize = 44;
    const WAV_RATE: u32 = 16_000;

    #[test]
    #[ignore = "downloads a Whisper model and transcribes a 16 kHz mono WAV"]
    fn a_spoken_wav_is_transcribed_with_the_default_model() -> Result<(), Box<dyn std::error::Error>>
    {
        let models = std::env::var(MODELS_VAR)?;
        let wav = std::fs::read(std::env::var(WAV_VAR)?)?;
        let samples: Vec<f32> = wav[WAV_HEADER..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)) / f32::from(i16::MAX))
            .collect();
        let model = ensure_model(Path::new(&models), VoiceModel::default(), |_| {})?;
        let text =
            Transcriber::load(&model)?.transcribe(&Audio::from_device(&samples, 1, WAV_RATE))?;
        assert!(!text.is_empty(), "{text}");
        Ok(())
    }
}
