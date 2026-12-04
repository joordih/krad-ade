use cpal::traits::HostTrait;
use cpal::{Device, Host};
use krad_domain::MicrophoneName;

use crate::error::VoiceError;

#[derive(Debug, PartialEq, Eq)]
enum Pick<T> {
    Chosen(T),
    SystemDefault,
    Missing,
}

fn pick<T>(
    devices: impl IntoIterator<Item = (MicrophoneName, T)>,
    wanted: Option<&MicrophoneName>,
) -> Pick<T> {
    let Some(wanted) = wanted else {
        return Pick::SystemDefault;
    };
    devices
        .into_iter()
        .find_map(|(name, device)| (&name == wanted).then_some(device))
        .map_or(Pick::Missing, Pick::Chosen)
}

fn named_inputs(host: &Host) -> Vec<(MicrophoneName, Device)> {
    match host.input_devices() {
        Ok(devices) => devices
            .map(|device| (MicrophoneName::new(device.to_string()), device))
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "the microphones could not be listed");
            Vec::new()
        }
    }
}

#[must_use]
#[tracing::instrument(skip_all)]
pub fn microphones() -> Vec<MicrophoneName> {
    let mut names: Vec<MicrophoneName> = named_inputs(&cpal::default_host())
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    names.dedup();
    names
}

pub(crate) fn input_device(wanted: Option<&MicrophoneName>) -> Result<Device, VoiceError> {
    let host = cpal::default_host();
    let devices = wanted.map_or_else(Vec::new, |_| named_inputs(&host));
    match pick(devices, wanted) {
        Pick::Chosen(device) => return Ok(device),
        Pick::Missing => tracing::warn!("the chosen microphone is gone, using the system default"),
        Pick::SystemDefault => {}
    }
    host.default_input_device().ok_or(VoiceError::NoMicrophone)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices() -> Vec<(MicrophoneName, u8)> {
        vec![
            (MicrophoneName::new("Built-in Microphone"), 1),
            (MicrophoneName::new("USB Headset"), 2),
        ]
    }

    #[test]
    fn no_choice_uses_the_system_default() {
        assert_eq!(pick(devices(), None), Pick::SystemDefault);
    }

    #[test]
    fn a_chosen_microphone_is_found_by_its_name() {
        let wanted = MicrophoneName::new("USB Headset");
        assert_eq!(pick(devices(), Some(&wanted)), Pick::Chosen(2));
    }

    #[test]
    fn a_microphone_that_is_gone_is_reported_missing() {
        let wanted = MicrophoneName::new("Unplugged Webcam");
        assert_eq!(pick(devices(), Some(&wanted)), Pick::Missing);
    }
}
