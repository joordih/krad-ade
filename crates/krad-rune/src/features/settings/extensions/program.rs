use super::{action, card, edit_settings, label, strip, Model, State};
use crate::runtime::extensions::{Activity, Phase, Status};
use crate::ui::plain_text::{plain_text, plain_title};
use crate::ui::widgets::{dot, BAD, GOLD, GREEN, MUTED, SUB, WHITE};
use crate::ui::Load;
use krad_domain::ExtensionId;
use rune::{col, El};

const TITLE: &str = "Program";
const SHORTCUTS_TITLE: &str = "Shortcuts";
const LOG_TITLE: &str = "Log";
const LOG_HEIGHT: f32 = 220.;
const NOT_STARTED: &str = "Not running. It starts when something needs it.";
const EMPTY_LOG: &str = "The program has not written anything yet.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Retry(ExtensionId),
    InstallRuntime(ExtensionId),
}

impl Model {
    pub(crate) fn managed_extension(&self) -> Option<ExtensionId> {
        self.extensions.target?;
        match &self.extensions.review {
            Load::Ready(item) => Some(item.entry.id.clone()),
            _ => None,
        }
    }

    pub(crate) fn show_program(&mut self, status: Option<Status>) -> bool {
        if self.extensions.program == status {
            return false;
        }
        self.extensions.program = status;
        true
    }

    pub(crate) fn take_program_ask(&mut self) -> Option<Ask> {
        self.extensions.ask.take()
    }
}

fn phase_line(activity: &Activity) -> (u32, String) {
    let (ink, text) = match &activity.phase {
        Phase::Starting => (GOLD, "Starting…".to_owned()),
        Phase::Running => (GREEN, "Running".to_owned()),
        Phase::Restarting => (GOLD, "Stopped. Starting again soon…".to_owned()),
        Phase::Installing => (GOLD, "Installing what it needs…".to_owned()),
        Phase::Failed { message, .. } => (BAD, plain_text(message)),
    };
    let text = match &activity.place {
        Some(place) => format!("{} · {text}", plain_title(place)),
        None => text,
    };
    (ink, text)
}

fn ask(key: &'static str, title: &'static str, wanted: Ask) -> El {
    action(key, title).on_press(move |s: &mut State| {
        edit_settings(s, |m| m.extensions.ask = Some(wanted.clone()));
    })
}

fn log(lines: &[String]) -> El {
    let mut body = col()
        .key("extension-log")
        .role("log")
        .label(LOG_TITLE)
        .max_h(LOG_HEIGHT)
        .scroll(rune::ScrollSpec::default())
        .gap(3.);
    if lines.is_empty() {
        return body.child(label(EMPTY_LOG, 13., MUTED));
    }
    for (index, line) in lines.iter().enumerate() {
        body = body.child(
            label(&plain_text(line), 12., SUB)
                .key(format!("extension-log-{index}"))
                .wrap(),
        );
    }
    body
}

pub(super) fn shortcuts(m: &Model) -> Option<El> {
    let status = m.extensions.program.as_ref()?;
    m.managed_extension()?;
    if status.shortcuts.is_empty() {
        return None;
    }
    let mut body = card().key("extension-shortcuts").py(16.).gap(6.);
    for (index, shortcut) in status.shortcuts.iter().enumerate() {
        body = body.child(
            label(&plain_text(shortcut), 13., SUB)
                .key(format!("extension-shortcut-{index}"))
                .wrap(),
        );
    }
    let title = label(SHORTCUTS_TITLE, 15., WHITE);
    Some(col().gap(10.).child(title).child(body))
}

pub(super) fn view(m: &Model) -> Option<El> {
    let status = m.extensions.program.as_ref()?;
    let id = m.managed_extension()?;
    if !status.has_program && status.problem.is_none() {
        return None;
    }
    let mut body = card().key("extension-program").py(16.).gap(10.);
    if let Some(problem) = &status.problem {
        body = body.child(label(&plain_text(problem), 13., BAD).wrap());
    }
    if status.has_program && status.activities.is_empty() {
        body = body.child(label(NOT_STARTED, 13., SUB).wrap());
    }
    for activity in &status.activities {
        let (ink, text) = phase_line(activity);
        body = body.child(
            strip(8.)
                .key(format!(
                    "extension-activity-{}",
                    activity.place.as_deref().unwrap_or_default()
                ))
                .child(dot(ink))
                .child(label(&text, 13., WHITE).grow(1.).min_w(0.).wrap()),
        );
    }
    let has_failed = |wanted: fn(&Phase) -> bool| {
        status
            .activities
            .iter()
            .any(|activity| wanted(&activity.phase))
    };
    let mut asks = strip(8.);
    if has_failed(|phase| matches!(phase, Phase::Failed { .. })) || status.problem.is_some() {
        asks = asks.child(ask("extension-retry", "Try again", Ask::Retry(id.clone())));
        if has_failed(|phase| {
            matches!(
                phase,
                Phase::Failed {
                    can_install: true,
                    ..
                }
            )
        }) {
            asks = asks.child(ask(
                "extension-install-runtime",
                "Install what it needs",
                Ask::InstallRuntime(id),
            ));
        }
        body = body.child(asks);
    }
    if status.has_program {
        body = body
            .child(super::divider())
            .child(label(LOG_TITLE, 13., MUTED))
            .child(log(&status.log));
    }
    Some(col().gap(10.).child(label(TITLE, 15., WHITE)).child(body))
}
