use super::super::{Load, Menu, Model};
use crate::{features::session::terminal::start::Target, ui, State};
use krad_domain::{EnvironmentName, TerminalId};
use krad_protocol::AgentRef;
use rune::{col, row, El, Tx};

const CANCEL: &str = "Cancel";
const CLOSE: &str = "Close terminal";

#[derive(Default)]
pub(in crate::shell) struct Closing {
    target: Option<Target>,
    title: String,
    result: Load<()>,
}

impl Closing {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
    }
}

impl Model {
    pub(in crate::shell) fn can_close_shell(&self) -> bool {
        !self.bridge.read_only()
            && !self.creation.pending()
            && !self.closing.pending()
            && (self.can_rename()
                || (self.can_add_chat_tab()
                    && self.environment().is_some_and(|env| self.ssh_ready(env))))
    }

    fn shell_to_close(&self, terminal: TerminalId) -> Option<(Target, String)> {
        if !self.can_close_shell()
            || !(self.visible_shell(true) == Some(terminal)
                || self.visible_shell(false) == Some(terminal))
        {
            return None;
        }
        let group = self.group()?;
        let session = group.sessions.get(self.selected()?)?;
        let pane = session.panes.iter().find(|p| p.id == terminal)?;
        let key = AgentRef {
            environment: EnvironmentName::new(self.environment()?.id.clone()),
            terminal,
        };
        Some((
            Target {
                host: self.bridge.workspace_host(&self.environment()?.id).clone(),
                key,
                session: session.id?,
                root: group.root.clone(),
            },
            pane.title.clone(),
        ))
    }

    pub(in crate::shell) fn ask_close_shell(&mut self, id: TerminalId, tx: &mut Tx) {
        if let Some((target, title)) = self.shell_to_close(id) {
            self.closing = Closing {
                target: Some(target),
                title,
                result: Load::Idle,
            };
            self.menu = Menu::CloseShell;
            tx.focus(CANCEL, true);
        }
    }

    pub(crate) fn ask_close_side_shell(&mut self, id: TerminalId, tx: &mut Tx) {
        self.ask_close_shell(id, tx);
    }

    fn confirm_close_shell(&mut self) {
        if self.menu != Menu::CloseShell || self.closing.pending() {
            return;
        }
        let Some(target) = self.closing.target.as_ref() else {
            return;
        };
        let current = self.shell_to_close(target.key.terminal);
        self.closing.result = match current {
            Some((now, title)) if now == *target && title == self.closing.title => {
                self.bridge.close_shell(now, title)
            }
            _ => Load::Failed("Terminal unavailable. Select it again.".into()),
        };
    }

    pub(in crate::shell) fn poll_closed_shell(&mut self, tx: &mut Tx) -> bool {
        if !self.closing.result.poll(tx) {
            return false;
        }
        if matches!(self.closing.result, Load::Failed(_)) {
            self.menu = Menu::CloseShell;
            return true;
        }
        if self.menu == Menu::CloseShell {
            self.menu = Menu::Closed;
        }
        if let Some(target) = std::mem::take(&mut self.closing).target {
            self.remove_shell(&target, tx);
        }
        true
    }

    fn remove_shell(&mut self, target: &Target, tx: &mut Tx) {
        let name = target.key.environment.as_str();
        let id = target.key.terminal;
        self.creation.forget_shell(name, target.session, id);
        let current = self.environment().is_some_and(|env| env.id == name)
            && self
                .group()
                .and_then(|g| g.sessions.get(self.selected()?))
                .and_then(|s| s.id)
                == Some(target.session);
        let hide = current && self.visible_shell(true) == Some(id);
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(session) = profile
            .environments
            .iter_mut()
            .find(|env| env.id == name)
            .and_then(|env| {
                env.groups
                    .iter_mut()
                    .find(|group| group.root == target.root)
            })
            .and_then(|g| g.sessions.iter_mut().find(|s| s.id == Some(target.session)))
        else {
            return;
        };
        let selected = self
            .detail
            .active(session)
            .and_then(|index| session.panes.get(index))
            .map(|p| p.id);
        session.panes.retain(|pane| pane.id != id);
        super::super::rename::refresh_detail(session);
        let others =
            (0..session.panes.len()).any(|at| crate::features::session::in_side_panel(session, at));
        if !current {
            return;
        }
        self.detail.hidden.remove(&id);
        if self.detail.split.pane == Some(id) {
            self.detail.split.pane = None;
            self.detail.split.start = false;
        }
        let next = session
            .panes
            .iter()
            .position(|p| Some(p.id) == selected)
            .or_else(|| {
                session
                    .panes
                    .iter()
                    .position(|p| !self.detail.hidden.contains(&p.id))
            })
            .or_else(|| (!session.panes.is_empty()).then_some(0));
        if let Some(index) = next {
            self.detail.hidden.remove(&session.panes[index].id);
            self.detail.select_pane(index);
        }
        if hide && !others {
            self.toggle_side_panel(tx);
        }
    }
}

pub(in crate::shell) fn form(m: &Model) -> El {
    let mut body = col()
        .key("close-shell-dialog")
        .role("dialog")
        .label(CLOSE)
        .gap(10.)
        .padding(8.)
        .child(
            super::super::content::caption(&format!("Close “{}”?", m.closing.title), ui::INK)
                .wrap(),
        )
        .child(
            super::super::content::caption(
                "This stops the shell, removes its tab and discards any unfinished command.",
                ui::MUTED,
            )
            .wrap(),
        );
    if m.closing.pending() {
        return body.child(ui::label("Closing…", ui::MUTED));
    }
    if let Load::Failed(error) = &m.closing.result {
        body = body.child(
            super::super::content::caption(error, ui::MUTED)
                .key("close-shell-error")
                .role("alert")
                .wrap(),
        );
    }
    body.child(
        row()
            .gap(6.)
            .child(
                super::super::workspace::action(CANCEL)
                    .press_on_return()
                    .on_press(|s: &mut State| s.home.menu = Menu::Closed),
            )
            .child(
                super::super::workspace::action(CLOSE)
                    .press_on_return()
                    .fill(crate::ui::theme::color(ui::SELECTED))
                    .on_press(|s: &mut State| s.home.confirm_close_shell()),
            ),
    )
}
