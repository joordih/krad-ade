use super::{editor, shortcuts::primary, Load, Model};
use crate::{
    features::palette::{self, Outcome},
    features::session::terminal,
    runtime::profile::{Pane, Session},
    Page, State,
};
use krad_domain::{NodeKind, TerminalId, TextScale};
use rune::{ChordMod, Cx, El, KeyEvent, KeyPlatform, Provided, Tx};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    Larger,
    Smaller,
    Reset,
}

const COMMANDS: [(Step, char, &str, &str, &str); 3] = [
    (Step::Larger, '=', "Larger text", "⌥⌘=", "Ctrl+Alt+="),
    (Step::Smaller, '-', "Smaller text", "⌥⌘-", "Ctrl+Alt+-"),
    (Step::Reset, '0', "Reset text size", "⌥⌘0", "Ctrl+Alt+0"),
];

struct Edit {
    environment: String,
    terminal: TerminalId,
    scale: TextScale,
    request: Load<()>,
}

#[derive(Default)]
pub(super) struct Edits {
    pending: VecDeque<Edit>,
    pub(super) error: Option<String>,
}

impl Model {
    fn text_session(&self) -> Option<&Session> {
        if !matches!(self.page, Page::Session | Page::Editor) {
            return None;
        }
        self.group()?.sessions.get(self.selected()?)
    }

    fn shown_chat<'a>(&self, s: &'a Session) -> Option<&'a Pane> {
        let index = if self.page == Page::Editor {
            editor::chat_pane(&self.detail, s)?
        } else {
            self.detail.active(s)?
        };
        s.panes.get(index).filter(|p| p.kind == NodeKind::Chat)
    }

    pub(crate) fn with_sizes(
        &self,
        cx: &mut Cx<State>,
        build: impl FnOnce(&mut Cx<State>) -> El,
    ) -> El {
        let Some(pane) = self
            .text_session()
            .and_then(|s| self.shown_chat(s))
            .filter(|p| p.text_scale != TextScale::default())
        else {
            return build(cx);
        };
        cx.provide(&Provided::new(pane.text_scale), build)
    }

    fn text_target(&self, focus: Option<&str>) -> Option<TerminalId> {
        if !self.can_create() || self.bridge.read_only() {
            return None;
        }
        let s = self.text_session()?;
        let chat = self
            .shown_chat(s)
            .filter(|_| self.page == Page::Editor || self.chat_covers == 0);
        let pane = if self.split_views > 0
            && (matches!(
                focus,
                Some(terminal::split::INPUT | terminal::split::SEARCH)
            ) || (chat.is_none() && self.terminal_views == 0))
        {
            s.panes.get(self.detail.split_index(s)?)?
        } else if self.terminal_views > 0
            && (chat.is_none() || matches!(focus, Some(terminal::INPUT_KEY | terminal::FIELD)))
        {
            s.panes.get(self.detail.shell(s)?)?
        } else {
            chat?
        };
        (!pane.cloud).then_some(pane.id)
    }

    pub(super) fn text_controls(
        &self,
        palette: &mut palette::Model,
        focus: Option<&str>,
        platform: KeyPlatform,
    ) {
        let Some(id) = self.text_target(focus) else {
            return;
        };
        for (step, _, title, mac, other) in COMMANDS {
            palette.add_control(
                title,
                "Current tab",
                if platform == KeyPlatform::Mac {
                    mac
                } else {
                    other
                },
                Outcome::TextSize(step, id),
            );
        }
    }

    pub(super) fn text_shortcut(&mut self, event: &KeyEvent, tx: &Tx) -> bool {
        let Some((step, ..)) = COMMANDS
            .into_iter()
            .find(|(_, key, ..)| primary(*key).with(ChordMod::Alt).matches_tx(event, tx))
        else {
            return false;
        };
        let Some(id) = self.text_target(tx.focused()) else {
            return false;
        };
        self.resize_text(step, id);
        true
    }

    pub(super) fn resize_text(&mut self, step: Step, terminal: TerminalId) {
        let Some(pane) = self
            .text_session()
            .and_then(|s| s.panes.iter().find(|p| p.id == terminal && !p.cloud))
        else {
            return;
        };
        let Some(env) = self.environment().filter(|e| e.local) else {
            return;
        };
        let environment = env.id.clone();
        let current = self
            .sizes
            .pending
            .iter()
            .rev()
            .find(|e| e.environment == environment && e.terminal == terminal)
            .map_or(pane.text_scale, |e| e.scale);
        let scale = match step {
            Step::Larger => current.bigger(),
            Step::Smaller => current.smaller(),
            Step::Reset => TextScale::default(),
        };
        if current == scale {
            return;
        }
        let request = self.bridge.resize_text(&environment, terminal, scale);
        self.sizes.pending.push_back(Edit {
            environment,
            terminal,
            scale,
            request,
        });
    }

    pub(super) fn poll_sizes(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Some(edit) = self.sizes.pending.front_mut() {
            edit.request.poll(tx);
            if matches!(edit.request, Load::Pending(_)) {
                break;
            }
            changed = true;
            self.sizes.error = None;
            if let Load::Failed(message) = &edit.request {
                self.sizes.error = Some(message.clone());
            } else {
                self.creation
                    .resize_text(&edit.environment, edit.terminal, edit.scale);
                if let Load::Ready(profile) = &mut self.profile {
                    if let Some(pane) = profile
                        .environments
                        .iter_mut()
                        .find(|e| e.id == edit.environment)
                        .into_iter()
                        .flat_map(|e| &mut e.groups)
                        .flat_map(|g| &mut g.sessions)
                        .flat_map(|s| &mut s.panes)
                        .find(|p| p.id == edit.terminal)
                    {
                        pane.text_scale = edit.scale;
                    }
                }
            }
            self.sizes.pending.pop_front();
        }
        changed
    }
}
