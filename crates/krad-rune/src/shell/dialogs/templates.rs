use super::super::{Load, Menu, Model};
use crate::{
    runtime::bridge::{Created, TemplatePlan},
    runtime::profile::Group,
};
use krad_domain::{review::Issue, ChatChoice, SessionTemplate, StoredTemplate, TemplateLaunch};
use rune::Tx;
use std::path::PathBuf;

pub(in crate::shell) mod agent;
pub(in crate::shell) mod docs;
pub(in crate::shell) const TEMPLATES: &str = "New session from a template…";
pub(in crate::shell) const ISSUES: &str = "New session from an issue…";
pub(in crate::shell) const CANCEL: &str = "Cancel";
const STALE: &str = "The active project changed. Select a template again.";

#[derive(Default)]
pub(in crate::shell) struct Picker {
    pub(in crate::shell) agent: Box<agent::Form>,
    pub(in crate::shell) project: Option<(String, PathBuf)>,
    pub(in crate::shell) catalog: Load<Vec<StoredTemplate>>,
    pub(in crate::shell) issues: Load<Vec<Issue>>,
    pub(in crate::shell) selected: Option<Box<SessionTemplate>>,
    pub(in crate::shell) plan: Option<Box<TemplatePlan>>,
    pub(in crate::shell) problem: Option<String>,
    result: Load<Created>,
}

impl Picker {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.result, Load::Pending(_))
    }
    fn stage(
        &mut self,
        launch: Result<TemplateLaunch, krad_domain::TemplateLaunchError>,
        bridge: &crate::runtime::bridge::Bridge,
    ) {
        let launch = match launch {
            Ok(launch) => launch,
            Err(error) => {
                self.problem = Some(error.to_string());
                return;
            }
        };
        let mut defaults = crate::features::chat::start::Model::default();
        bridge.sync_defaults(&mut defaults);
        let harness = launch.harness.unwrap_or(defaults.harness);
        let choice = ChatChoice {
            model: launch.model.clone().or_else(|| {
                if harness == defaults.harness {
                    defaults.choice
                } else {
                    None
                }
            }),
            mode: Some(krad_domain::PermissionMode::Manual),
            ..ChatChoice::default()
        };
        self.plan = Some(Box::new(TemplatePlan {
            launch,
            harness,
            choice,
        }));
    }
}

impl Model {
    pub(in crate::shell) fn can_use_templates(&self) -> bool {
        self.can_close_workspace()
            && self.local_project().is_some_and(|(_, group)| {
                group.id.is_some() && krad_domain::parse_wsl_path(&group.root).is_none()
            })
    }

    pub(in crate::shell) fn open_templates(&mut self, issues: bool, tx: &mut Tx) {
        if !self.can_use_templates() {
            return;
        }
        let Some((env, group)) = self.local_project() else {
            return;
        };
        let project = (env.id.clone(), group.root.clone());
        self.templates = Picker {
            project: Some(project.clone()),
            ..Picker::default()
        };
        self.menu = Menu::Templates;
        if issues {
            self.template_issues(SessionTemplate::for_issue());
        } else {
            self.templates.catalog.start(move || {
                krad_repo::read_session_templates(&krad_host::HostLink::Local, &project.1)
                    .map_err(|e| e.to_string())
            });
        }
        tx.focus(CANCEL, true);
    }

    fn template_issues(&mut self, template: SessionTemplate) {
        let Some((env, root)) = self.templates.project.clone() else {
            return;
        };
        self.templates.selected = Some(Box::new(template));
        self.templates.issues = self.bridge.issues(env, root);
    }

    pub(in crate::shell) fn pick_template_row(&mut self, index: usize, tx: &mut Tx) {
        if self.menu != Menu::Templates || self.templates.pending() {
            return;
        }
        self.templates.problem = None;
        let launch = if let Some(template) = &self.templates.selected {
            let Load::Ready(issues) = &self.templates.issues else {
                return;
            };
            let Some(issue) = issues.get(index) else {
                return;
            };
            template.launch(Some(issue))
        } else {
            let Load::Ready(templates) = &self.templates.catalog else {
                return;
            };
            let Some(template) = templates
                .get(index)
                .and_then(|item| item.template.as_ref().ok())
            else {
                return;
            };
            if template.uses_issue() {
                self.template_issues(template.clone());
                tx.focus(CANCEL, true);
                return;
            }
            template.launch(None)
        };
        self.templates.stage(launch, &self.bridge);
        tx.focus(CANCEL, true);
    }

    pub(in crate::shell) fn template_back(&mut self, tx: &mut Tx) {
        if self.templates.pending() {
            return;
        }
        self.templates.problem = None;
        if self.templates.plan.take().is_none() {
            self.templates.selected = None;
            self.templates.issues = Load::Idle;
        }
        tx.focus(CANCEL, true);
    }

    fn same_template_project(&self) -> bool {
        self.local_project().is_some_and(|(env, g)| {
            self.templates
                .project
                .as_ref()
                .is_some_and(|(id, root)| *id == env.id && *root == g.root)
        })
    }

    pub(in crate::shell) fn confirm_template(&mut self) {
        if self.menu != Menu::Templates || self.templates.pending() {
            return;
        }
        if !self.same_template_project() || !self.can_use_templates() {
            self.templates.problem = Some(STALE.into());
            return;
        }
        let Some((env, root)) = self.templates.project.clone() else {
            return;
        };
        let plan = if self.templates.agent.open {
            match self.templates.agent.plan(&self.bridge) {
                Ok(build) => crate::runtime::bridge::SessionLaunch::Agent(build()),
                Err(message) => {
                    self.templates.problem = Some(message.into());
                    return;
                }
            }
        } else if let Some(plan) = &self.templates.plan {
            crate::runtime::bridge::SessionLaunch::Chat(plan.as_ref().clone())
        } else {
            return;
        };
        self.templates.problem = None;
        self.templates.result = self.bridge.launch_template(env, root, plan);
    }

    pub(in crate::shell) fn poll_templates(&mut self, tx: &mut Tx) -> bool {
        if self.menu != Menu::Templates && !self.templates.pending() {
            if self.templates.project.is_some() {
                self.templates = Picker::default();
            }
            return false;
        }
        if !matches!(self.templates.result, Load::Failed(_)) && !self.templates.result.poll(tx) {
            return self.templates.agent.poll(tx)
                | self.templates.catalog.poll(tx)
                | self.templates.issues.poll(tx);
        }
        match std::mem::take(&mut self.templates.result) {
            Load::Failed(message) => {
                self.templates.problem = Some(message);
                self.menu = Menu::Templates;
            }
            Load::Ready(created) => {
                let show = self.menu == Menu::Templates && self.same_template_project();
                let agent = self.templates.agent.open;
                if self.templates.agent.docs.is_some() && self.same_template_project() {
                    self.reset_notes();
                }
                let terminal = created.id;
                self.templates = Picker::default();
                if self.menu == Menu::Templates {
                    self.menu = Menu::Closed;
                }
                if let Some((group, index)) = self.keep_template(created, agent) {
                    if show {
                        self.open_in_group(group, index);
                        if agent {
                            self.detail.terminal.focus_agent(terminal);
                            tx.request_poll();
                        } else {
                            tx.focus("chat-draft", false);
                        }
                    }
                } else {
                    self.templates.problem =
                        Some("Session created. Reload the workspace to open it.".into());
                    self.menu = Menu::Templates;
                }
            }
            _ => {}
        }
        true
    }

    fn keep_template(&mut self, created: Created, agent: bool) -> Option<(usize, usize)> {
        let data = created.data;
        if let Some((text, error)) = created.rejected {
            self.bridge.recover(
                krad_protocol::AgentRef {
                    environment: data.name.clone(),
                    terminal: created.id,
                },
                text,
                error,
            );
        }
        let Load::Ready(profile) = &mut self.profile else {
            return None;
        };
        let env = profile
            .environments
            .iter_mut()
            .find(|env| env.id == data.name.as_str())?;
        let source = data.group_of(created.id)?;
        if !env.groups.iter().any(|g| g.root == source.root) {
            env.groups.push(Group {
                id: Some(source.id),
                root: source.root.clone(),
                name: source.name.clone(),
                worktree: source.worktree.clone(),
                ..Group::default()
            });
        }
        let (group, index) = env.insert_session(
            &data,
            created.id,
            if agent {
                krad_domain::NodeKind::Terminal
            } else {
                krad_domain::NodeKind::Chat
            },
        )?;
        self.creation.remember_template(env, group, index);
        Some((group, index))
    }
}

#[cfg(test)]
mod tests;
