use crate::runtime::bridge::extension_tabs::Edit;
use crate::shell::Model;
use crate::ui::Load;
use crate::Page;
use krad_domain::{EnvironmentName, ExtensionTab, ShownExtensionViews, TerminalId};
use krad_extensions::api::view::Tone;
use rune::Tx;
use std::time::Instant;

const SOURCE: &str = "Extensions";

#[derive(Default)]
pub(in crate::shell) struct Edits {
    pending: Vec<Load<()>>,
    revealing: Option<(EnvironmentName, ExtensionTab)>,
}

impl Model {
    pub(super) fn open_extension_tab(
        &mut self,
        environment: EnvironmentName,
        tab: ExtensionTab,
        title: String,
    ) {
        let env = self
            .environment()
            .filter(|env| env.id == environment.as_str());
        let project = env.and_then(|_| self.group());
        let edit = Edit::Open {
            group: project.and_then(|group| group.id),
            session: project
                .zip(self.selected())
                .and_then(|(group, index)| group.sessions.get(index)?.id),
            tab: tab.clone(),
            title,
        };
        self.extension_edits.revealing = Some((environment.clone(), tab));
        self.edit_extension_views(environment, edit);
    }

    pub(super) fn close_extension_tab(
        &mut self,
        environment: EnvironmentName,
        terminal: TerminalId,
    ) {
        self.edit_extension_views(environment, Edit::Close(terminal));
    }

    pub(super) fn remember_extension_views(
        &mut self,
        environment: EnvironmentName,
        shown: ShownExtensionViews,
    ) {
        self.edit_extension_views(environment, Edit::Remember(shown));
    }

    fn edit_extension_views(&mut self, environment: EnvironmentName, edit: Edit) {
        let request = self.bridge.edit_extension_views(environment, edit);
        self.extension_edits.pending.push(request);
    }

    pub(super) fn show_extension_tab(
        &mut self,
        environment: &EnvironmentName,
        terminal: TerminalId,
    ) -> bool {
        let found = self
            .environment()
            .filter(|env| env.id == environment.as_str())
            .and_then(|env| {
                env.groups.iter().enumerate().find_map(|(group, project)| {
                    let sessions = project.sessions.iter().enumerate();
                    sessions.into_iter().find_map(|(index, session)| {
                        let pane = session.panes.iter().position(|pane| pane.id == terminal)?;
                        Some((group, index, pane))
                    })
                })
            });
        let Some((group, index, pane)) = found else {
            return false;
        };
        if self.page != Page::Session || self.group != group || self.selected() != Some(index) {
            self.open_in_group(group, index);
        }
        self.detail.hidden.remove(&terminal);
        self.keep_session_open(index);
        self.detail.select_pane(pane);
        true
    }

    fn reveal_opened_tab(&mut self) -> bool {
        let Some((environment, tab)) = &self.extension_edits.revealing else {
            return false;
        };
        let opened = self
            .environment()
            .filter(|env| env.id == environment.as_str())
            .and_then(|env| {
                let sessions = env.groups.iter().flat_map(|group| &group.sessions);
                let mut panes = sessions.flat_map(|session| &session.panes);
                panes
                    .find(|pane| pane.extension.as_deref() == Some(tab))
                    .map(|pane| pane.id)
            });
        let (environment, Some(terminal)) = (environment.clone(), opened) else {
            return false;
        };
        self.extension_edits.revealing = None;
        self.show_extension_tab(&environment, terminal)
    }

    pub(super) fn poll_extension_edits(&mut self, now: Instant, tx: &mut Tx) -> bool {
        let mut is_changed = false;
        for mut request in std::mem::take(&mut self.extension_edits.pending) {
            request.poll(tx);
            match request {
                Load::Pending(_) => self.extension_edits.pending.push(request),
                Load::Failed(reason) => {
                    self.extension_edits.revealing = None;
                    self.extension_toasts
                        .show(SOURCE, Tone::Error, &reason, now);
                    is_changed = true;
                }
                Load::Idle | Load::Ready(()) => {}
            }
        }
        self.reveal_opened_tab() | is_changed
    }

    pub(in crate::shell) fn close_extension_tabs(&mut self, closing: &[crate::shell::OpenTab]) {
        let Some(environment) = self
            .environment()
            .map(|env| EnvironmentName::new(env.id.clone()))
        else {
            return;
        };
        let closed: Vec<TerminalId> = closing
            .iter()
            .filter_map(|tab| {
                let mut panes = self.tab_owner(tab)?.panes.iter();
                let pane = panes.find(|pane| Some(pane.id) == tab.id())?;
                (pane.kind == krad_domain::NodeKind::Extension).then_some(pane.id)
            })
            .collect();
        for terminal in closed {
            self.close_extension_tab(environment.clone(), terminal);
        }
    }
}
