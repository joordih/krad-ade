use super::super::Bridge;
use super::extensions;
use crate::features::editor::toolchains;
use crate::runtime::mutations;
use crate::ui::Load;
use krad_client::InProcess;
use krad_domain::{
    EnvironmentName, EnvironmentViewPreferences, ExtensionTab, GroupId, NodeEdit, SessionEdit,
    SessionId, ShownExtensionViews, TerminalId,
};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};

const NO_WORKSPACE: &str = "The workspace changed. Try again.";
const OFFLINE: &str = "Runtime unavailable";

pub(crate) enum Edit {
    Open {
        session: Option<SessionId>,
        group: Option<GroupId>,
        tab: ExtensionTab,
        title: String,
    },
    Close(TerminalId),
    Remember(ShownExtensionViews),
}

pub(in crate::runtime::bridge) struct Job {
    dir: PathBuf,
    environment: EnvironmentName,
    edit: Edit,
    reply: Sender<Result<(), String>>,
}

fn remembered(
    value: &mut serde_json::Value,
    environment: &EnvironmentName,
    shown: &ShownExtensionViews,
) -> Result<bool, String> {
    let written = |shown: &ShownExtensionViews| serde_json::to_value(shown);
    let name = serde_json::to_value(environment).map_err(|error| error.to_string())?;
    let environments = value
        .as_object_mut()
        .ok_or("Unsupported view.json")?
        .entry("environments")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or("Unsupported view.json")?;
    let shown_now = written(shown).map_err(|error| error.to_string())?;
    if let Some(saved) = environments.iter_mut().find(|saved| saved["name"] == name) {
        let before = saved.get("extension_views").cloned();
        let before = before.unwrap_or_else(|| serde_json::json!({}));
        if before == shown_now {
            return Ok(false);
        }
        saved["extension_views"] = shown_now;
        return Ok(true);
    }
    if shown.is_empty() {
        return Ok(false);
    }
    let mut added = EnvironmentViewPreferences::new(environment.clone());
    added.extension_views = shown.clone();
    environments.push(serde_json::to_value(added).map_err(|error| error.to_string())?);
    Ok(true)
}

impl Job {
    pub(super) fn run(self, client: &InProcess) {
        let result = match &self.edit {
            Edit::Remember(shown) => self.remember(shown),
            Edit::Open { .. } | Edit::Close(_) => self.edit_tabs(client),
        };
        if self.reply.send(result).is_err() {
            tracing::debug!("nobody waits for the extension tab");
        }
    }

    fn edit_tabs(&self, client: &InProcess) -> Result<(), String> {
        let all = super::snapshot(client)?;
        let data = all
            .iter()
            .find(|env| env.name == self.environment)
            .ok_or(NO_WORKSPACE)?;
        match &self.edit {
            Edit::Open {
                session,
                group,
                tab,
                title,
            } => {
                if let Some(session) = session.filter(|id| data.active_session != Some(*id)) {
                    mutations::edit(client, data, SessionEdit::Select { session })?;
                }
                let edit = NodeEdit::OpenExtensionTab {
                    group: *group,
                    tab: tab.clone(),
                    title: title.clone(),
                };
                mutations::edit(client, data, edit)
            }
            Edit::Close(terminal) => {
                let terminal = *terminal;
                mutations::edit(client, data, NodeEdit::Close { terminal })
            }
            Edit::Remember(_) => Ok(()),
        }
    }

    fn remember(&self, shown: &ShownExtensionViews) -> Result<(), String> {
        let (mut value, _) = toolchains::preferences(&self.dir)?;
        if !remembered(&mut value, &self.environment, shown)? {
            return Ok(());
        }
        toolchains::write_preferences(&self.dir, &value)
    }
}

impl Bridge {
    pub(crate) fn edit_extension_views(
        &self,
        environment: EnvironmentName,
        edit: Edit,
    ) -> Load<()> {
        let Some(dir) = &self.profile_dir else {
            return Load::Failed(OFFLINE.into());
        };
        let (reply, receiver) = channel();
        let job = Job {
            dir: dir.clone(),
            environment,
            edit,
            reply,
        };
        if self.send_extension_job(extensions::Job::Views(Box::new(job))) {
            Load::Pending(receiver)
        } else {
            Load::Failed(OFFLINE.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_shown_view_is_saved_without_touching_the_rest_of_the_file() -> Result<(), String> {
        let environment = EnvironmentName::new("main".to_owned());
        let shown = ShownExtensionViews {
            sidebar: Some(ExtensionTab {
                extension: "docker".to_owned(),
                view: "containers".to_owned(),
                instance: None,
            }),
            side_panel: None,
        };
        let nothing = ShownExtensionViews::default();
        let mut value = json!({"version": 1, "environments": [{"name": "main", "later": true}]});
        assert!(!remembered(&mut value, &environment, &nothing)?);
        assert!(remembered(&mut value, &environment, &shown)?);
        assert!(!remembered(&mut value, &environment, &shown)?);
        let saved = json!({"sidebar": {"extension": "docker", "view": "containers"}});
        let environments = json!([{"name": "main", "later": true, "extension_views": saved}]);
        assert_eq!(value, json!({"version": 1, "environments": environments}));
        let mut empty = json!({"version": 1});
        assert!(remembered(&mut empty, &environment, &shown)?);
        assert_eq!(empty["environments"][0]["extension_views"], saved);
        Ok(())
    }
}
