use super::{Load, Model};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::Seat,
    ui::tokens::{button, icon, SOFT},
    Page, State,
};
use krad_voice::{Recording, Transcriber};
use rune::{El, TextEdit, Tx};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

#[derive(Default, Clone)]
pub(super) struct Engine(Arc<Mutex<Option<(krad_domain::VoiceModel, Transcriber)>>>);

const MIC: Mark = Mark::new(
    Glyph::Mic,
    "M5 4a3 3 0 0 1 6 0v3a3 3 0 0 1-6 0ZM2.5 7a5.5 5.5 0 0 0 11 0M8 12.5V15M5 15h6",
);
const STOP: Mark = Mark::new(Glyph::Stop, "M4 4h8v8H4Z");

#[derive(Default)]
pub(crate) struct Dictation {
    recording: Rc<Cell<bool>>,
    result: Load<String>,
    progress: Arc<AtomicU64>,
    displayed: u64,
}

pub(super) struct Active {
    owner: Rc<Cell<bool>>,
    audio: Recording,
}

impl Dictation {
    #[cfg(test)]
    pub(crate) fn pending_transcript(&mut self) -> std::sync::mpsc::Sender<Result<String, String>> {
        let (send, recv) = std::sync::mpsc::channel();
        self.result = Load::Pending(recv);
        send
    }

    pub(crate) fn busy(&self) -> bool {
        self.recording.get() || matches!(self.result, Load::Pending(_))
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        if let Load::Failed(message) = &self.result {
            Some(message)
        } else {
            None
        }
    }

    pub(crate) fn control(&self, pending: bool, seat: Seat) -> El {
        if matches!(self.result, Load::Pending(_)) {
            let text = if self.displayed > 0 && self.displayed < 100 {
                format!("↓ {}%", self.displayed)
            } else {
                "Whisper…".to_owned()
            };
            return crate::ui::tokens::label(text, 12., SOFT).role("status");
        }
        let (name, path, color) = if self.recording.get() {
            ("Stop and transcribe", STOP, 0xf0_7171)
        } else {
            ("Dictate with Whisper", MIC, SOFT)
        };
        let control = button(name).help(name).w(32.).child(icon(path, 16., color));
        if pending {
            control.disabled(true)
        } else {
            control.on_press(move |s: &mut State| s.home.toggle_voice(seat))
        }
    }

    pub(crate) fn poll(&mut self, draft: &mut TextEdit, tx: &mut Tx) -> bool {
        if !self.result.poll(tx) {
            let percent = self.progress.load(Ordering::Relaxed);
            return std::mem::replace(&mut self.displayed, percent) != percent;
        }
        if let Load::Ready(text) = &self.result {
            append(draft, text);
            self.result = Load::Idle;
        }
        true
    }
}

fn append(draft: &mut TextEdit, spoken: &str) {
    let spoken = spoken.trim();
    if spoken.is_empty() {
        return;
    }
    let prefix = &draft.text;
    let gap = if prefix.is_empty() || prefix.ends_with(char::is_whitespace) {
        ""
    } else {
        " "
    };
    crate::features::chat::pictures::append(draft, &format!("{gap}{spoken}"));
}

fn transcribe(
    audio: Recording,
    model: krad_domain::VoiceModel,
    engine: &Engine,
    progress: &AtomicU64,
) -> Result<String, String> {
    let models = krad_store::voice_models_dir().ok_or("Voice models folder unavailable")?;
    let audio = audio.finish().map_err(|e| e.to_string())?;
    // Only the background worker holds the cache lock. Serializing here also
    // keeps two drafts from downloading into the same partial file.
    let mut cached = engine.0.lock().map_err(|_| "Whisper unavailable")?;
    if cached.as_ref().is_none_or(|(loaded, _)| *loaded != model) {
        let loaded = krad_voice::ensure_model(&models, model, |d| {
            progress.store(
                d.received.saturating_mul(100) / d.total.max(1),
                Ordering::Relaxed,
            );
        })
        .and_then(|path| Transcriber::load(&path))
        .map_err(|e| e.to_string())?;
        *cached = Some((model, loaded));
    }
    let (_, loaded) = cached.as_ref().ok_or("Whisper unavailable")?;
    loaded.transcribe(&audio).map_err(|e| e.to_string())
}

impl Model {
    fn uses_start_draft(&self) -> bool {
        self.page == Page::NewChat || self.start_chat.switching()
    }

    fn toggle_voice(&mut self, seat: Seat) {
        let settings = self
            .settings_ref()
            .map_or_else(krad_domain::VoiceSettings::default, |m| {
                m.applied().voice.clone()
            });
        let in_start = self.uses_start_draft();
        let mut active = self.recording.take();
        let whisper = self.whisper.clone();
        let voice = match seat {
            Seat::Main if in_start => &mut self.start_chat.voice,
            Seat::Main => &mut self.chat.voice,
            Seat::Subagent => &mut self.subagent_chat_mut().voice,
        };
        if let Some(active) = active.take() {
            active.owner.set(false);
            if Rc::ptr_eq(&active.owner, &voice.recording) {
                let engine = whisper;
                let progress = Arc::clone(&voice.progress);
                voice.displayed = 0;
                progress.store(0, Ordering::Relaxed);
                voice
                    .result
                    .start(move || transcribe(active.audio, settings.model, &engine, &progress));
            }
        } else if !voice.busy() {
            voice.result = Load::Idle;
            voice.recording.set(true);
            self.recording = Some(Active {
                owner: Rc::clone(&voice.recording),
                audio: krad_voice::start_recording(settings.microphone),
            });
        }
    }

    pub(super) fn poll_voice(&mut self, tx: &mut Tx) -> bool {
        let current = match self.page {
            _ if self.uses_start_draft() => Some(&self.start_chat.voice),
            Page::Session | Page::Editor if self.chat_key().is_some() => Some(&self.chat.voice),
            _ => None,
        };
        let beside = self.subagent_shown().then(|| &self.subagent_chat().voice);
        if self.recording.as_ref().is_some_and(|active| {
            ![current, beside]
                .into_iter()
                .flatten()
                .any(|voice| Rc::ptr_eq(&active.owner, &voice.recording))
        }) {
            if let Some(active) = self.recording.take() {
                active.owner.set(false);
            }
            return true;
        }
        let heard_beside = self.subagent_chat_mut().poll_voice(tx);
        let heard = if self.uses_start_draft() {
            self.start_chat.voice.poll(&mut self.start_chat.draft, tx)
        } else {
            self.chat.poll_voice(tx)
        };
        heard | heard_beside
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn completed_dictation_stays_with_its_original_draft() {
        use crate::State;
        let mut rt = rune::Runtime::new(
            State::default(),
            |_, _| rune::col(),
            (640., 480.),
            rune::Env::new(true, 1.),
        );
        let send = rt.state.home.chat.voice.pending_transcript();
        rt.state.home.chat.restore_draft("notes".into());
        let mut original = std::mem::take(&mut rt.state.home.chat);
        assert!(original.voice.busy());
        assert!(send.send(Ok("dictated".into())).is_ok());
        rt.update(|s, tx| {
            assert!(!s.home.chat.poll_voice(tx));
            assert_eq!(s.home.chat.draft_text(), "");
            assert!(original.poll_voice(tx));
        });
        assert!(!original.voice.busy());
        assert_eq!(original.draft_text(), "notes dictated");
    }

    #[test]
    fn speech_preserves_draft_spacing() {
        for (start, want) in [("", "hola"), ("uno", "uno hola"), ("uno\n", "uno\nhola")] {
            let mut draft = rune::TextEdit::new(start);
            super::append(&mut draft, " hola ");
            assert_eq!(draft.text, want);
        }
    }
}
