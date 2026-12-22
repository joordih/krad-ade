use super::super::{
    content::{caption, menu_surface},
    workspace::action,
    Model,
};
use crate::{
    ui::theme::color,
    ui::{BACKDROP, INK, MUTED, SELECTED},
    State,
};
use krad_domain::{PromptAsker, PromptKind};
use krad_protocol::{HostPrompt, PromptId};
use rune::{
    col, row, secret_input, spacer, Color, El, Key, ScrollSpec, SecretInput, SecretString,
    TextStyle, Tx,
};

const CANCEL: &str = "host-prompt-cancel";
const SUBMIT: &str = "host-prompt-submit";
const INPUT: &str = "host-prompt-secret";
const WIDTH: f32 = 450.;
const MARGIN: f32 = 18.;

#[derive(Default)]
pub(in crate::shell) struct Form {
    active: Option<PromptId>,
    secret: SecretInput,
    sending: bool,
    origin: Option<String>,
}

impl Model {
    pub(in crate::shell) fn sync_prompt(&mut self, tx: &mut Tx) -> bool {
        let prompt = self.bridge.prompt();
        if self.sign_in.active == prompt.map(|p| p.prompt) {
            return false;
        }
        if self.sign_in.active.is_none() {
            self.sign_in.origin = tx.focused().map(str::to_owned);
        }
        self.sign_in.secret.clear_and_hide();
        self.sign_in.sending = false;
        self.sign_in.active = prompt.map(|p| p.prompt);
        if let Some(prompt) = prompt {
            tx.focus(
                if prompt.kind == PromptKind::Secret {
                    INPUT
                } else {
                    CANCEL
                },
                false,
            );
        } else if let Some(key) = self.sign_in.origin.take() {
            tx.focus(key, false);
        }
        true
    }

    fn reply(&mut self, id: PromptId, accept: bool) {
        if self.sign_in.active != Some(id) || self.sign_in.sending {
            return;
        }
        let Some(prompt) = self.bridge.prompt().filter(|p| p.prompt == id) else {
            return;
        };
        let answer = if accept {
            Some(match prompt.kind {
                PromptKind::Confirm => SecretString::new("yes"),
                PromptKind::Secret if self.sign_in.secret.is_empty() => return,
                PromptKind::Secret => self.sign_in.secret.take_secret(),
            })
        } else {
            None
        };
        self.sign_in.secret.clear_and_hide();
        self.sign_in.sending = self.bridge.reply_to_prompt(id, answer);
    }

    pub(in crate::shell) fn prompt_key(&mut self, key: &Key) -> Option<bool> {
        let id = self.sign_in.active?;
        if *key == Key::Escape {
            self.reply(id, false);
            return Some(true);
        }
        Some(false)
    }

    fn requester(&self, prompt: &HostPrompt) -> String {
        match &prompt.asker {
            PromptAsker::Runner { runner } => self
                .bridge
                .cloud_runners()
                .iter()
                .find(|r| r.id == *runner)
                .map_or_else(
                    || format!("Cloud runner {runner}"),
                    |r| format!("{} · {}", r.name.as_str(), r.destination),
                ),
            PromptAsker::Host { destination } => format!("SSH · {destination}"),
            PromptAsker::Git => "Git".into(),
            _ => "Krad".into(),
        }
    }
}

fn input(form: &Form, id: PromptId) -> El {
    secret_input(&form.secret, TextStyle::new(14., 400.))
        .key(INPUT)
        .label("Secret response")
        .h(36.)
        .px(10.)
        .radius(6.)
        .fill(color(BACKDROP))
        .color(color(INK))
        .on_secret_edit_opt(move |s: &mut State| {
            let form = &mut s.home.sign_in;
            (form.active == Some(id) && !form.sending).then_some(&mut form.secret)
        })
        .on_input_key(move |s: &mut State, event, _| {
            if event.key == Key::Enter {
                s.home.reply(id, true);
                return true;
            }
            false
        })
}

fn buttons(form: &Form, prompt: &HostPrompt) -> El {
    let id = prompt.prompt;
    let trust = prompt.kind == PromptKind::Confirm;
    let mut accept = action(if trust {
        "Trust and connect"
    } else {
        "Sign in"
    })
    .key(SUBMIT);
    if trust || !form.secret.is_empty() {
        accept = accept
            .fill(color(SELECTED))
            .on_press(move |s: &mut State| s.home.reply(id, true));
    } else {
        accept = accept.focusable(false);
    }
    row()
        .gap(6.)
        .flex_wrap()
        .child(spacer())
        .child(
            action("Cancel")
                .key(CANCEL)
                .press_on_return()
                .on_press(move |s: &mut State| s.home.reply(id, false)),
        )
        .child(accept)
}

pub(in crate::shell) fn view(m: &Model, (width, height): (f32, f32)) -> Option<El> {
    let prompt = m.bridge.prompt()?;
    let id = prompt.prompt;
    let form = &m.sign_in;
    let title = if prompt.kind == PromptKind::Confirm {
        "Verify host identity"
    } else {
        "Sign in"
    };
    let mut panel = menu_surface()
        .key(format!("host-prompt-{}", id.0))
        .role("dialog")
        .label(title)
        .modal(false, move |s: &mut State| s.home.reply(id, false))
        .w(WIDTH.min((width - 2. * MARGIN).max(0.)))
        .max_h((height - 2. * MARGIN).max(0.))
        .scroll(ScrollSpec::default())
        .padding(MARGIN)
        .gap(12.)
        .child(caption(title, INK))
        .child(caption(&m.requester(prompt), INK).wrap())
        .child(caption(&prompt.text, MUTED).wrap().selectable(true));
    if form.sending {
        panel = panel.child(caption("Waiting for the runtime…", MUTED));
    } else {
        if prompt.kind == PromptKind::Secret {
            panel = panel.child(input(form, id));
        }
        panel = panel.child(buttons(form, prompt));
    }
    Some(
        col()
            .key("host-prompt-overlay")
            .absolute(0., 0.)
            .size(width, height)
            .fill(Color::BLACK.alpha(0.46))
            .center()
            .items_center()
            .child(panel),
    )
}
