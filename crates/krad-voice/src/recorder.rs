use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::fmt::Display;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use krad_domain::MicrophoneName;

use crate::audio::Audio;
use crate::error::VoiceError;
use crate::microphone::input_device;

const LONGEST_RECORDING: Duration = Duration::from_mins(5);
const STOP_CHECK: Duration = Duration::from_millis(50);
const RECORDER_GONE: &str = "the recording thread stopped unexpectedly";

#[derive(Debug)]
pub struct Recording {
    stop: Sender<()>,
    worker: JoinHandle<Result<Audio, VoiceError>>,
}

#[must_use]
pub fn start_recording(chosen: Option<MicrophoneName>) -> Recording {
    let (stop, stopped) = channel();
    let worker = thread::spawn(move || record_until(chosen.as_ref(), &stopped));
    Recording { stop, worker }
}

impl Recording {
    /// # Errors
    ///
    /// [`VoiceError`] when there is no microphone, it cannot be opened, or
    /// what it recorded is too short to transcribe.
    pub fn finish(self) -> Result<Audio, VoiceError> {
        self.stop.send(()).unwrap_or_default();
        self.worker
            .join()
            .map_err(|_| VoiceError::Microphone(RECORDER_GONE.to_owned()))?
    }
}

fn microphone(error: impl Display) -> VoiceError {
    VoiceError::Microphone(error.to_string())
}

#[tracing::instrument(skip_all)]
fn record_until(
    chosen: Option<&MicrophoneName>,
    stopped: &Receiver<()>,
) -> Result<Audio, VoiceError> {
    let device = input_device(chosen)?;
    let supported = device.default_input_config().map_err(microphone)?;
    let config = supported.config();
    let (sender, chunks) = channel();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&device, &config, sender),
        SampleFormat::I16 => input_stream::<i16>(&device, &config, sender),
        SampleFormat::U16 => input_stream::<u16>(&device, &config, sender),
        SampleFormat::I32 => input_stream::<i32>(&device, &config, sender),
        SampleFormat::I8 => input_stream::<i8>(&device, &config, sender),
        SampleFormat::U8 => input_stream::<u8>(&device, &config, sender),
        other => Err(microphone(format!("{other:?} samples are not supported"))),
    }?;
    stream.play().map_err(microphone)?;
    tracing::info!(
        rate = config.sample_rate,
        channels = config.channels,
        "recording started"
    );
    let started = Instant::now();
    let mut samples: Vec<f32> = Vec::new();
    while started.elapsed() < LONGEST_RECORDING {
        match stopped.recv_timeout(STOP_CHECK) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => samples.extend(chunks.try_iter().flatten()),
        }
    }
    drop(stream);
    samples.extend(chunks.try_iter().flatten());
    let audio = Audio::from_device(&samples, config.channels, config.sample_rate);
    tracing::info!(seconds = audio.seconds(), "recording finished");
    if audio.is_too_short() {
        return Err(VoiceError::Silent);
    }
    Ok(audio)
}

fn input_stream<T>(
    device: &Device,
    config: &StreamConfig,
    sender: Sender<Vec<f32>>,
) -> Result<Stream, VoiceError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream::<T, _, _>(
            *config,
            move |data: &[T], _| {
                let chunk = data
                    .iter()
                    .map(|sample| sample.to_sample::<f32>())
                    .collect();
                sender.send(chunk).unwrap_or_default();
            },
            |error| tracing::warn!(%error, "the microphone stream failed"),
            None,
        )
        .map_err(microphone)
}
