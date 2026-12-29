use super::{edit, empty_session, local_root, pane_node, project, snapshot, CHANGED, TIMEOUT};
use krad_client::InProcess;
use krad_domain::{
    AgentPreset, ChatChoice, EnvironmentData, LaunchIntent, ModelId, NodeEdit, NodePlace,
    TerminalId, TerminalNode,
};
use krad_protocol::{AgentRef, Command, Reply, TerminalCommand};
use std::path::Path;

pub(crate) struct Agent {
    pub(crate) preset: AgentPreset,
    pub(crate) prompt: String,
    pub(crate) model: Option<ModelId>,
    pub(crate) branch: Option<String>,
    pub(crate) docs_sources: Option<Vec<String>>,
}

impl Agent {
    pub(crate) fn check(
        &self,
        client: &InProcess,
        environment: &str,
        root: &Path,
    ) -> Result<(), String> {
        local_root(environment, root)?;
        if krad_domain::parse_wsl_path(root).is_some() || self.preset.program().is_none() {
            return Err("Select a local terminal agent.".into());
        }
        if self.prompt.trim().is_empty() || self.prompt.contains('\0') {
            return Err("Enter a task for the agent.".into());
        }
        if let Some(branch) = &self.branch {
            if krad_domain::sanitize_worktree_name(branch).as_ref() != Some(branch) {
                return Err("Check the worktree name.".into());
            }
        }
        project(&snapshot(client, environment.into(), self.preset)?, root)?;
        Ok(())
    }

    pub(crate) fn open(
        &self,
        client: &InProcess,
        environment: &str,
        root: &Path,
    ) -> Result<(EnvironmentData, TerminalId), String> {
        self.check(client, environment, root)?;
        let title = if self.docs_sources.is_some() {
            "docs"
        } else {
            self.preset.display_name()
        };
        let (opened, group, session, id) =
            empty_session(client, environment.into(), root, self.preset, title.into())?;
        let mut node = pane_node(id, group, None, ChatChoice::default(), None);
        node.title = TerminalNode::first_title(title, id);
        edit(
            client,
            &opened,
            NodeEdit::Open {
                node: Box::new(node),
                place: NodePlace::Tab { anchor: None },
            },
        )?;
        let data = snapshot(client, environment.into(), self.preset)?;
        if project(&data, root)? != group
            || data.active_session != Some(session)
            || data.session_of(id) != Some(session)
            || !data.nodes.iter().any(|node| {
                node.id == id
                    && node.kind == krad_domain::NodeKind::Terminal
                    && node.group == Some(group)
                    && node.cloud.is_none()
            })
        {
            return Err(CHANGED.into());
        }
        let cmd = TerminalCommand::Open {
            terminal: AgentRef {
                environment: data.name.clone(),
                terminal: id,
            },
            intent: LaunchIntent::Agent {
                preset: self.preset,
                prompt: self.prompt.clone(),
                model: self.model.clone(),
            },
            cwd: Some(root.to_owned()),
        };
        let handle = client.handle();
        match handle
            .send(handle.next_request(), Command::Terminal(cmd))
            .wait_timeout(TIMEOUT)
            .map_err(|error| error.to_string())?
        {
            Reply::Accepted => Ok((data, id)),
            Reply::Refused { message, .. } => Err(message),
        }
    }
}
