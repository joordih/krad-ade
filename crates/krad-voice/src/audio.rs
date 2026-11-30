const WHISPER_RATE: u16 = 16_000;
const MIN_SECONDS: f64 = 0.3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    pub(crate) samples: Vec<f32>,
}

impl Audio {
    pub(crate) fn from_device(interleaved: &[f32], channels: u16, rate: u32) -> Self {
        Self {
            samples: resampled(&mono(interleaved, channels), rate),
        }
    }

    #[must_use]
    pub fn seconds(&self) -> f64 {
        u32::try_from(self.samples.len()).map_or(f64::MAX, f64::from) / f64::from(WHISPER_RATE)
    }

    pub(crate) fn is_too_short(&self) -> bool {
        self.seconds() < MIN_SECONDS
    }
}

fn mono(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let channels = channels.max(1);
    interleaved
        .chunks(usize::from(channels))
        .map(|frame| {
            let count = u16::try_from(frame.len()).unwrap_or(channels);
            frame.iter().sum::<f32>() / f32::from(count)
        })
        .collect()
}

fn resampled(samples: &[f32], from: u32) -> Vec<f32> {
    let to = u64::from(WHISPER_RATE);
    let from = u64::from(from);
    let Ok(length) = u64::try_from(samples.len()) else {
        return Vec::new();
    };
    if from == to || from == 0 {
        return samples.to_vec();
    }
    (0..length * to / from)
        .filter_map(|frame| {
            let scaled = frame * from;
            let before = usize::try_from(scaled / to).ok()?;
            let rest = u16::try_from(scaled % to).ok()?;
            let weight = f32::from(rest) / f32::from(WHISPER_RATE);
            let first = *samples.get(before)?;
            let second = samples.get(before + 1).copied().unwrap_or(first);
            Some(first * (1.0 - weight) + second * weight)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_frames_become_their_average() {
        assert_eq!(mono(&[1.0, 0.0, 0.5, 0.5, -1.0, 1.0], 2), [0.5, 0.5, 0.0]);
        assert_eq!(mono(&[0.2, 0.4], 1), [0.2, 0.4]);
    }

    #[test]
    fn a_device_rate_is_brought_to_whisper_s_rate() {
        let second = vec![0.5; 48_000];
        let audio = Audio::from_device(&second, 1, 48_000);
        assert_eq!(audio.samples.len(), 16_000);
        assert!((audio.seconds() - 1.0).abs() < f64::EPSILON);
        assert_eq!(resampled(&[0.0, 1.0], 8_000), [0.0, 0.5, 1.0, 1.0]);
        assert_eq!(resampled(&[0.25, 0.5], 16_000), [0.25, 0.5]);
    }

    #[test]
    fn a_tap_on_the_button_is_too_short_to_transcribe() {
        assert!(Audio::from_device(&[0.0; 1_000], 1, 16_000).is_too_short());
        assert!(!Audio::from_device(&vec![0.0; 16_000], 1, 16_000).is_too_short());
    }
}
