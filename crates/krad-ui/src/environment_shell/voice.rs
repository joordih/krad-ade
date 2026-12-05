use futures::channel::mpsc::unbounded;
use futures::StreamExt as _;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use krad_domain::{TerminalId, ToastKind, VoiceModel};
use krad_voice::{
    ensure_model, start_recording, ModelDownload, Recording, Transcriber, VoiceError,
};
use std::sync::Arc;

use super::surface::ChatPlace;
use super::EnvironmentShell;
use crate::components::{icon, tooltip_view, IconName};
use crate::theme::{palette, ICON_SM, RADIUS_MD};

const VOICE_PREFIX: &str = "surface-voice";
const VOICE_SIZE: f32 = 24.0;
const PERCENT: u64 = 100;
const WORD_GAP: &str = " ";
const TOOLTIP_DICTATE: &str = "Dictate (Whisper, on this computer)";
const TOOLTIP_STOP: &str = "Stop and transcribe";
const TOOLTIP_TRANSCRIBING: &str = "Transcribing…";
const TOOLTIP_DOWNLOADING: &str = "Downloading the voice model";
const NO_MODELS_FOLDER: &str = "There is no folder to keep the voice model in";
const NOTHING_HEARD: &str = "Nothing was heard, so nothing was written";

enum VoiceStep {
    Recording(Recording),
    Downloading(Option<ModelDownload>),
    Transcribing,
}

#[derive(Default)]
pub(super) struct Voice {
    active: Option<(ChatPlace, TerminalId, VoiceStep)>,
    transcriber: Option<(VoiceModel, Arc<Transcriber>)>,
}

type Transcribed = Result<(Arc<Transcriber>, String), VoiceError>;

fn download_percent(download: ModelDownload) -> u64 {
    if download.total == 0 {
        return 0;
    }
    download.received.saturating_mul(PERCENT) / download.total
}

fn tooltip(step: Option<&VoiceStep>) -> String {
    match step {
        None => TOOLTIP_DICTATE.to_owned(),
        Some(VoiceStep::Recording(_)) => TOOLTIP_STOP.to_owned(),
        Some(VoiceStep::Downloading(Some(download))) => {
            format!("{TOOLTIP_DOWNLOADING} {}%", download_percent(*download))
        }
        Some(VoiceStep::Downloading(None) | VoiceStep::Transcribing) => {
            TOOLTIP_TRANSCRIBING.to_owned()
        }
    }
}

fn joined(current: &str, spoken: &str) -> String {
    if current.is_empty() || current.ends_with(char::is_whitespace) {
        spoken.to_owned()
    } else {
        format!("{WORD_GAP}{spoken}")
    }
}

impl EnvironmentShell {
    fn voice_step_of(&self, id: TerminalId) -> Option<&VoiceStep> {
        let place = self.chat_place();
        self.chat
            .voice
            .active
            .as_ref()
            .filter(|(env, owner, _)| *env == place && *owner == id)
            .map(|(_, _, step)| step)
    }

    pub(super) fn voice_control(&self, id: TerminalId, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let step = self.voice_step_of(id);
        let (glyph, color) = match step {
            None => (IconName::Mic, pal.text_muted),
            Some(VoiceStep::Recording(_)) => (IconName::Stop, pal.error_fg),
            Some(VoiceStep::Downloading(_) | VoiceStep::Transcribing) => {
                (IconName::Loading, pal.text_muted)
            }
        };
        let text = tooltip(step);
        let busy = self.chat.voice.active.is_some() && step.is_none();
        div()
            .id((VOICE_PREFIX, id.as_u64()))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(VOICE_SIZE))
            .rounded(px(RADIUS_MD))
            .when(!busy, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(pal.bg_hover))
                    .on_click(cx.listener(move |this: &mut Self, _, window, cx| {
                        this.toggle_voice(id, window, cx);
                    }))
            })
            .tooltip(move |_, cx| tooltip_view(text.clone().into(), cx))
            .child(icon(glyph, ICON_SM, color))
            .into_any_element()
    }

    fn toggle_voice(&mut self, id: TerminalId, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.chat_place();
        match self.chat.voice.active.take() {
            None => {
                self.chat.voice.active = Some((
                    place,
                    id,
                    VoiceStep::Recording(start_recording(
                        self.runtime.settings.voice.microphone.clone(),
                    )),
                ));
            }
            Some((owner_place, owner, VoiceStep::Recording(recording)))
                if owner_place == place && owner == id =>
            {
                self.chat.voice.active = Some((place.clone(), id, VoiceStep::Downloading(None)));
                self.transcribe_recording(place, id, recording, window, cx);
            }
            busy => self.chat.voice.active = busy,
        }
        cx.notify();
    }

    fn transcribe_recording(
        &mut self,
        place: ChatPlace,
        id: TerminalId,
        recording: Recording,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = self.runtime.settings.voice.model;
        let cached = self
            .chat
            .voice
            .transcriber
            .as_ref()
            .filter(|(loaded, _)| *loaded == model)
            .map(|(_, transcriber)| Arc::clone(transcriber));
        let Some(models) = krad_store::voice_models_dir() else {
            self.chat.voice.active = None;
            return self.push_toast(ToastKind::Error, NO_MODELS_FOLDER.to_owned());
        };
        let (progress, mut downloads) = unbounded();
        let work = cx.background_spawn(async move {
            let audio = recording.finish()?;
            let transcriber = if let Some(transcriber) = cached {
                transcriber
            } else {
                let path = ensure_model(&models, model, |download| {
                    progress.unbounded_send(download).unwrap_or_default();
                })?;
                Arc::new(Transcriber::load(&path)?)
            };
            let text = transcriber.transcribe(&audio)?;
            Ok((transcriber, text))
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Some(download) = downloads.next().await {
                this.update(cx, |shell, cx| shell.voice_downloading(download, cx))
                    .unwrap_or_default();
            }
            let transcribed: Transcribed = work.await;
            this.update_in(cx, |shell, window, cx| {
                shell.voice_finished(&place, id, model, transcribed, window, cx);
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn voice_downloading(&mut self, download: ModelDownload, cx: &mut Context<Self>) {
        if let Some((_, _, step)) = self.chat.voice.active.as_mut() {
            *step = if download.received >= download.total {
                VoiceStep::Transcribing
            } else {
                VoiceStep::Downloading(Some(download))
            };
            cx.notify();
        }
    }

    fn voice_finished(
        &mut self,
        place: &ChatPlace,
        id: TerminalId,
        model: VoiceModel,
        outcome: Transcribed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chat.voice.active = None;
        cx.notify();
        let spoken = match outcome {
            Ok((transcriber, spoken)) => {
                self.chat.voice.transcriber = Some((model, transcriber));
                spoken
            }
            Err(VoiceError::Silent) => {
                return self.push_toast(ToastKind::Info, NOTHING_HEARD.to_owned())
            }
            Err(error) => return self.push_toast(ToastKind::Error, error.to_string()),
        };
        if spoken.is_empty() {
            return self.push_toast(ToastKind::Info, NOTHING_HEARD.to_owned());
        }
        let Some(input) = self
            .live(place)
            .and_then(|live| live.chats.get(&id))
            .map(|chat| chat.input.clone())
        else {
            return;
        };
        input.update(cx, |input, cx| {
            let text = joined(&input.value(), &spoken);
            input.insert(text, window, cx);
            input.focus(window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_text_joins_what_is_typed_with_one_space() {
        assert_eq!(joined("", "hola"), "hola");
        assert_eq!(joined("fix the", "tests"), " tests");
        assert_eq!(joined("fix the ", "tests"), "tests");
    }

    #[test]
    fn the_button_tells_each_step_and_the_download_s_progress() {
        assert_eq!(tooltip(None), TOOLTIP_DICTATE);
        assert_eq!(
            tooltip(Some(&VoiceStep::Transcribing)),
            TOOLTIP_TRANSCRIBING
        );
        let halfway = ModelDownload {
            received: 95,
            total: 190,
        };
        assert_eq!(
            tooltip(Some(&VoiceStep::Downloading(Some(halfway)))),
            format!("{TOOLTIP_DOWNLOADING} 50%")
        );
        assert_eq!(
            download_percent(ModelDownload {
                received: 1,
                total: 0
            }),
            0
        );
    }
}
