use super::management::{Action, AgentDelete, Confirmation};
use super::{Sheet, View, CANCEL, FIND};
use crate::ui::Load;
use krad_domain::{AcpAgentId, AgentPreset, ChatChoice, EnvironmentName, ResumeId};
use krad_protocol::{Answer, ChatCommand, Command};
use rune::{TextEdit, Tx};
use std::path::PathBuf;

impl super::Model {
    pub(in crate::shell) fn archive_agents(&self) -> Vec<(AcpAgentId, String)> {
        let Some(env) = self.environment().filter(|env| env.local) else {
            return Vec::new();
        };
        self.bridge.acp_agents(&env.id)
    }

    fn archive_target(&self) -> Option<(String, PathBuf)> {
        let (env, project, _) = self.archive_project()?;
        Some((env.id.clone(), project.root.clone()))
    }

    fn start_agent_sessions(&mut self, agent: AcpAgentId) {
        let Some((environment, root)) = self.archive_target() else {
            return;
        };
        self.archive.sessions = self.bridge.ask(
            Command::Chat(ChatCommand::AcpSessions {
                environment: EnvironmentName::new(environment),
                root,
                agent,
            }),
            |answer| match answer {
                Answer::AcpSessions(list) => Some(*list),
                _ => None,
            },
        );
    }

    pub(in crate::shell) fn switch_archive_view(&mut self, view: View, tx: &mut Tx) {
        if self.menu != super::Menu::Archive
            || self.archive.confirmation.is_some()
            || self.archive.view == view
        {
            return;
        }
        self.archive.view = view;
        self.archive.rows.take();
        self.archive.query = TextEdit::default();
        if view == View::AgentSessions {
            let agents = self.archive_agents();
            if self
                .archive
                .agent
                .is_none_or(|agent| !agents.iter().any(|(id, _)| *id == agent))
            {
                self.archive.agent = agents.first().map(|(id, _)| *id);
            }
            if let Some(agent) = self.archive.agent {
                self.start_agent_sessions(agent);
            } else {
                self.archive.sessions = Load::Idle;
            }
        } else {
            self.archive.sessions = Load::Idle;
        }
        tx.focus(FIND, false);
    }

    pub(in crate::shell) fn pick_agent_session_agent(&mut self, agent: AcpAgentId, tx: &mut Tx) {
        if self.menu != super::Menu::Archive
            || self.archive.view != View::AgentSessions
            || self.archive.confirmation.is_some()
            || self.archive.pending()
        {
            return;
        }
        if self.archive.agent == Some(agent)
            && matches!(self.archive.sessions, Load::Pending(_) | Load::Ready(_))
        {
            tx.focus(FIND, false);
            return;
        }
        self.archive.agent = Some(agent);
        self.start_agent_sessions(agent);
        tx.focus(FIND, false);
    }

    pub(in crate::shell) fn open_agent_session(&mut self, agent: AcpAgentId, session: ResumeId) {
        if self.menu != super::Menu::Archive
            || self.archive.confirmation.is_some()
            || !self.can_reopen()
        {
            return;
        }
        let Some((environment, root)) = self.archive_target() else {
            return;
        };
        self.archive.opening = self.bridge.create_resumed(
            environment,
            root,
            AgentPreset::Acp(agent),
            ChatChoice::default(),
            session,
        );
    }

    pub(in crate::shell) fn ask_delete_agent_session(
        &mut self,
        agent: AcpAgentId,
        session: ResumeId,
        title: &str,
        tx: &mut Tx,
    ) {
        if self.menu != super::Menu::Archive
            || self.archive.confirmation.is_some()
            || self.archive.pending()
        {
            return;
        }
        let Some((environment, root)) = self.archive_target() else {
            return;
        };
        let label = title.trim();
        let label = if label.is_empty() {
            "Untitled session"
        } else {
            label
        };
        let deleted = AgentDelete {
            environment: EnvironmentName::new(environment),
            root,
            agent,
            session,
        };
        self.archive.confirmation = Some(Confirmation {
            action: Action::DeleteAgentSession(deleted),
            title: format!("Delete agent session “{label}”?"),
            detail: "This removes the session from the agent's own history.".to_owned(),
            accept: "Delete",
        });
        self.archive.deleting = Load::Idle;
        tx.focus(CANCEL, true);
    }

    pub(in crate::shell) fn finish_agent_open(&mut self, tx: &mut Tx) {
        let Load::Ready(created) = std::mem::take(&mut self.archive.opening) else {
            return;
        };
        let inserted = {
            let Load::Ready(profile) = &mut self.profile else {
                return;
            };
            let Some(env) = profile
                .environments
                .iter_mut()
                .find(|env| env.id == created.data.name.as_str())
            else {
                return;
            };
            env.insert_chat(&created.data, created.id)
                .map(|(group, index)| {
                    let project = (env.id.clone(), env.groups[group].root.clone());
                    let session = env.groups[group].sessions[index].clone();
                    (group, index, project, session)
                })
        };
        let Some((group, index, project, session)) = inserted else {
            self.archive.opening =
                Load::Failed("Chat created but not available in this project.".into());
            return;
        };
        self.creation.keep_temporary(project, session);
        self.archive = Sheet::default();
        self.open_in_group(group, index);
        if self.chat_key().is_some() {
            tx.focus("chat-draft", false);
        }
    }

    pub(in crate::shell) fn finish_agent_delete(&mut self, tx: &mut Tx) {
        let Load::Ready(()) = std::mem::replace(&mut self.archive.deleting, Load::Idle) else {
            return;
        };
        let Some(confirmation) = self.archive.confirmation.take() else {
            return;
        };
        if let Action::DeleteAgentSession(deleted) = confirmation.action {
            if let Load::Ready(list) = &mut self.archive.sessions {
                list.sessions
                    .retain(|session| session.id != deleted.session);
            }
        }
        if self.menu == super::Menu::Archive {
            tx.focus(FIND, false);
        }
    }
}
