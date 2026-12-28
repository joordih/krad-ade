use crate::runtime::extensions::SlotKey;
use crate::ui::plain_text::{plain_text, plain_title};
use crate::ui::widgets::{c, dot, hair, label, strip, ACTIVE, GOLD, GREEN, RED, SUB, WHITE};
use crate::State;
use krad_extensions::api::protocol::{ProgressParams, ProgressState};
use krad_extensions::api::view::Tone;
use krad_extensions::api::ProgressToken;
use rune::{col, row, El, Tx};
use std::time::{Duration, Instant};

const MAX_KEPT: usize = 4;
const LIFETIME: Duration = Duration::from_secs(5);
const LONG_LIFETIME: Duration = Duration::from_secs(10);
const WIDTH: f32 = 360.;
const EDGE: f32 = 16.;
const BOTTOM: f32 = 24.;
const BORDER: u32 = 0x3a_3a3a;
const NAME_SEPARATOR: &str = ": ";
const DISMISS: &str = "Dismiss";

struct Progress {
    key: SlotKey,
    token: ProgressToken,
    title: String,
}

struct Toast {
    id: u64,
    extension: String,
    message: String,
    tone: Tone,
    until: Option<Instant>,
    progress: Option<Progress>,
}

#[derive(Default)]
pub(crate) struct Toasts {
    shown: Vec<Toast>,
    last: u64,
}

const fn lifetime(tone: Tone) -> Duration {
    match tone {
        Tone::Warning | Tone::Error => LONG_LIFETIME,
        Tone::Neutral | Tone::Info | Tone::Success => LIFETIME,
    }
}

const fn ink(tone: Tone) -> u32 {
    match tone {
        Tone::Neutral | Tone::Info => SUB,
        Tone::Success => GREEN,
        Tone::Warning => GOLD,
        Tone::Error => RED,
    }
}

fn without_name<'a>(message: &'a str, extension: &str) -> &'a str {
    message
        .strip_prefix(extension)
        .and_then(|rest| rest.strip_prefix(NAME_SEPARATOR))
        .unwrap_or(message)
}

fn reported(title: &str, message: Option<&str>, percent: Option<u8>) -> String {
    let mut text = title.to_owned();
    if let Some(message) = message {
        text = format!("{text} · {message}");
    }
    if let Some(percent) = percent {
        text = format!("{text} · {percent}%");
    }
    plain_text(&text)
}

impl Toasts {
    fn push(&mut self, mut toast: Toast) {
        self.last = self.last.wrapping_add(1);
        toast.id = self.last;
        self.shown.push(toast);
        if self.shown.len() > MAX_KEPT {
            let oldest = self
                .shown
                .iter()
                .position(|toast| toast.progress.is_none())
                .unwrap_or_default();
            self.shown.remove(oldest);
        }
    }

    pub(crate) fn show(&mut self, extension: &str, tone: Tone, message: &str, now: Instant) {
        self.push(Toast {
            id: 0,
            extension: plain_title(extension),
            message: plain_text(without_name(message, extension)),
            tone,
            until: Some(now + lifetime(tone)),
            progress: None,
        });
    }

    pub(super) fn track(&mut self, key: SlotKey, extension: &str, params: ProgressParams) {
        let ProgressParams { token, state } = params;
        let at = self.shown.iter().position(|toast| {
            toast
                .progress
                .as_ref()
                .is_some_and(|progress| progress.key == key && progress.token == token)
        });
        match (state.bounded(), at) {
            (ProgressState::Begin { title }, None) => self.push(Toast {
                id: 0,
                extension: plain_title(extension),
                message: plain_text(&title),
                tone: Tone::Info,
                until: None,
                progress: Some(Progress { key, token, title }),
            }),
            (ProgressState::Begin { title }, Some(at)) => {
                let toast = &mut self.shown[at];
                toast.message = plain_text(&title);
                toast.progress = Some(Progress { key, token, title });
            }
            (ProgressState::Report { message, percent }, Some(at)) => {
                let toast = &mut self.shown[at];
                if let Some(progress) = &toast.progress {
                    toast.message = reported(&progress.title, message.as_deref(), percent);
                }
            }
            (ProgressState::End, Some(at)) => {
                self.shown.remove(at);
            }
            (ProgressState::Report { .. } | ProgressState::End, None) => {}
        }
    }

    pub(super) fn forget(&mut self, key: &SlotKey) {
        self.shown.retain(|toast| {
            toast
                .progress
                .as_ref()
                .is_none_or(|progress| progress.key != *key)
        });
    }

    fn dismiss(&mut self, id: u64) {
        self.shown.retain(|toast| toast.id != id);
    }

    pub(super) fn poll(&mut self, now: Instant, tx: &mut Tx) -> bool {
        let before = self.shown.len();
        self.shown
            .retain(|toast| toast.until.is_none_or(|until| until > now));
        if let Some(next) = self.shown.iter().filter_map(|toast| toast.until).min() {
            tx.wake_after(next.saturating_duration_since(now));
        }
        self.shown.len() != before
    }

    #[cfg(test)]
    pub(crate) fn messages(&self) -> Vec<&str> {
        self.shown
            .iter()
            .map(|toast| toast.message.as_str())
            .collect()
    }
}

fn card(toast: &Toast) -> El {
    let id = toast.id;
    let dismiss = row()
        .key("dismiss")
        .label(format!("{DISMISS} {}", toast.extension))
        .role("button")
        .focusable(true)
        .press_on_return()
        .px(8.)
        .h(26.)
        .radius(6.)
        .center()
        .hover(hair())
        .child(label(DISMISS, 13., SUB))
        .on_press(move |s: &mut State| s.home.extension_toasts.dismiss(id));
    strip(10.)
        .key(format!("extension-toast-{id}"))
        .role(if matches!(toast.tone, Tone::Error) {
            "alert"
        } else {
            "status"
        })
        .label(format!("{}: {}", toast.extension, toast.message))
        .w_full()
        .py(9.)
        .pl(15.)
        .pr(9.)
        .radius(8.)
        .border(1., c(BORDER))
        .fill(c(ACTIVE))
        .shadow(16., 48., c(0).alpha(0.6))
        .child(dot(ink(toast.tone)))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(&toast.extension, 12., SUB).truncate_fade())
                .child(label(&toast.message, 13., WHITE).wrap()),
        )
        .child(dismiss)
}

pub(crate) fn view(toasts: &Toasts, width: f32) -> Option<El> {
    if toasts.shown.is_empty() {
        return None;
    }
    let mut stack = col()
        .key("extension-toasts")
        .pin(None, None, Some(EDGE), Some(BOTTOM))
        .w(WIDTH.min(width - 2. * EDGE))
        .gap(8.);
    for toast in &toasts.shown {
        stack = stack.child(card(toast));
    }
    Some(stack)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Result<SlotKey, Box<dyn std::error::Error>> {
        Ok(SlotKey {
            extension: "docker".parse()?,
            environment: None,
        })
    }

    fn progress(state: ProgressState) -> Result<ProgressParams, Box<dyn std::error::Error>> {
        Ok(ProgressParams {
            token: "pull".parse()?,
            state,
        })
    }

    #[test]
    fn progress_updates_in_place_and_leaves_when_it_ends() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut toasts = Toasts::default();
        let begin = ProgressState::Begin {
            title: "Pulling web".into(),
        };
        toasts.track(key()?, "Docker", progress(begin)?);
        let report = ProgressState::Report {
            message: Some("layer 2".into()),
            percent: Some(140),
        };
        toasts.track(key()?, "Docker", progress(report)?);
        assert_eq!(toasts.messages(), ["Pulling web · layer 2 · 100%"]);
        toasts.track(key()?, "Docker", progress(ProgressState::End)?);
        assert_eq!(toasts.messages(), Vec::<&str>::new());
        Ok(())
    }

    #[test]
    fn a_stopped_program_takes_its_progress_but_not_its_messages(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut toasts = Toasts::default();
        toasts.show("Docker", Tone::Error, "It stopped", Instant::now());
        let begin = ProgressState::Begin {
            title: "Pulling web".into(),
        };
        toasts.track(key()?, "Docker", progress(begin)?);
        toasts.forget(&key()?);
        assert_eq!(toasts.messages(), ["It stopped"]);
        Ok(())
    }

    #[test]
    fn only_the_newest_messages_are_kept_and_hidden_marks_are_removed() {
        let mut toasts = Toasts::default();
        for index in 0..=MAX_KEPT {
            let message = format!("message\u{202e} {index}");
            toasts.show("Docker", Tone::Info, &message, Instant::now());
        }
        assert_eq!(toasts.messages().len(), MAX_KEPT);
        assert_eq!(toasts.messages().first(), Some(&"message 1"));
    }
}
