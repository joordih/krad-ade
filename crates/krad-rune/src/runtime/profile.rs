mod filter;
mod sessions;
mod sync;
pub(crate) use filter::SessionFilter;
pub(crate) use sessions::tab_order;
mod transcript;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
pub(crate) use transcript::{Transcript, TranscriptPage};

use krad_domain::{
    EnvironmentData, GroupId, Layout, PersistedLayout, RuntimeState, ViewPreferences,
    LAST_SINGLE_FILE_VERSION, LAYOUT_SCHEMA_VERSION,
};
use krad_store::{config_dir, KraddieProfileFiles, KraddieShelf, LayoutFile, ShelvedAutomation};

#[derive(Clone, Debug, Default)]
pub(crate) struct Profile {
    pub(crate) legacy: bool,
    pub(crate) active: usize,
    pub(crate) environments: Vec<Environment>,
    pub(crate) kraddies: Vec<KraddieRecord>,
}

#[derive(Clone, Debug)]
pub(crate) struct KraddieRecord {
    pub(crate) person: krad_domain::Kraddie,
    pub(crate) profile: KraddieProfileFiles,
    pub(crate) chats: krad_domain::DigestBook,
    pub(crate) routines: Vec<ShelvedAutomation>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Environment {
    pub(crate) archive: std::sync::Arc<krad_domain::Archive>,
    pub(crate) name: String,
    pub(crate) host: String,
    pub(crate) local: bool,
    pub(crate) selected_group: usize,
    pub(crate) id: String,
    pub(crate) groups: Vec<Group>,
    pub(crate) variants: krad_domain::VariantRuns,
    pub(crate) extension_views: krad_domain::ShownExtensionViews,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Group {
    pub(crate) id: Option<GroupId>,
    pub(crate) worktree: Option<krad_domain::WorktreeOrigin>,
    pub(crate) name: String,
    pub(crate) root: PathBuf,
    pub(crate) sessions: Vec<Session>,
    pub(crate) reviews: Vec<Review>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Review {
    pub(crate) session: Option<krad_domain::SessionId>,
    pub(crate) title: String,
    pub(crate) changes: Option<krad_domain::SessionChanges>,
    pub(crate) comments: Vec<krad_domain::DiffComment>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Session {
    pub(crate) layout: Option<Box<krad_domain::SessionPanes>>,
    pub(crate) placement: Option<krad_domain::CloudPlacement>,
    pub(crate) id: Option<krad_domain::SessionId>,
    pub(crate) focused: Option<krad_domain::TerminalId>,
    pub(crate) last_chat: Option<krad_domain::TerminalId>,
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) panes: Vec<Pane>,
    pub(crate) waiting: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Pane {
    pub(crate) text_scale: krad_domain::TextScale,
    pub(crate) id: krad_domain::TerminalId,
    pub(crate) cloud: bool,
    pub(crate) title: String,
    pub(crate) kind: krad_domain::NodeKind,
    pub(crate) lines: std::sync::Arc<[String]>,
    pub(crate) file: Option<Box<krad_domain::OpenFile>>,
    pub(crate) transcript: Option<Transcript>,
    pub(crate) extension: Option<Box<krad_domain::ExtensionTab>>,
}

pub(crate) fn project_file<'a>(root: &Path, file: &'a krad_domain::OpenFile) -> Option<&'a Path> {
    if matches!(&file.view,krad_domain::FileView::Commit(id) if id.0.parse::<krad_domain::GitObjectId>().is_err())
        || !krad_domain::is_rooted(root)
        || krad_domain::parse_wsl_path(root).is_some()
    {
        return None;
    }
    let path = file.path.strip_prefix(root).unwrap_or(&file.path);
    (!path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_))))
    .then_some(path)
}

pub(crate) fn load() -> Result<Profile, String> {
    let dir = config_dir().ok_or("No Krad configuration directory")?;
    let (layout, file) = read_layout(&dir)?;
    let mut profile = Profile::from(layout);
    profile.legacy = file.is_none();
    if crate::COMPANIONS_ENABLED {
        profile.read_kraddies(&dir.join("kraddies"));
    }
    Ok(profile)
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

pub(crate) fn read_layout(dir: &Path) -> Result<(Layout, Option<PathBuf>), String> {
    let file = LayoutFile::State.path_in(dir);
    if let Some(bytes) = read_optional(&file)? {
        let state: RuntimeState =
            serde_json::from_slice(&bytes).map_err(|error| format!("state.json: {error}"))?;
        if state.version > LAYOUT_SCHEMA_VERSION {
            return Err(format!("Unsupported state version {}", state.version));
        }
        if state.environments.is_empty() && !state.unreadable.is_empty() {
            return Err("No readable environments in state.json".to_owned());
        }
        let view = read_optional(&LayoutFile::View.path_in(dir))?
            .and_then(|bytes| serde_json::from_slice::<ViewPreferences>(&bytes).ok())
            .filter(|view| view.version <= LAYOUT_SCHEMA_VERSION)
            .unwrap_or_default();
        return Ok((Layout { state, view }, Some(file)));
    }
    let Some(bytes) = read_optional(&dir.join("layout.json"))? else {
        return Ok((Layout::default(), Some(file)));
    };
    let legacy: PersistedLayout =
        serde_json::from_slice(&bytes).map_err(|error| format!("layout.json: {error}"))?;
    if legacy.version > LAST_SINGLE_FILE_VERSION {
        return Err(format!("Unsupported layout version {}", legacy.version));
    }
    Ok((legacy.into(), None))
}

impl From<Layout> for Profile {
    fn from(mut layout: Layout) -> Self {
        let active = layout
            .state
            .environments
            .iter()
            .position(|env| Some(&env.name) == layout.view.active.as_ref())
            .unwrap_or_default();
        Self {
            active,
            environments: layout
                .state
                .environments
                .into_iter()
                .map(|mut data| {
                    layout.view.dress(&mut data);
                    Environment::from(data)
                })
                .collect(),
            ..Self::default()
        }
    }
}

impl Profile {
    fn read_kraddies(&mut self, dir: &Path) {
        let files = KraddieShelf::at(dir.to_owned());
        self.kraddies = files
            .read_all_without_migration()
            .into_iter()
            .map(|read| {
                let id = read.kraddie.id();
                KraddieRecord {
                    person: read.kraddie,
                    profile: files.read_profile(&id),
                    chats: files.read_digests_in_place(&id).unwrap_or_default(),
                    routines: read.automations,
                }
            })
            .collect();
    }
}

impl From<EnvironmentData> for Environment {
    fn from(mut data: EnvironmentData) -> Self {
        data.enter_sessions();
        let groups = sessions::groups(&mut data);
        let host = if cfg!(target_os = "macos") && data.host.is_local() {
            "this Mac".to_owned()
        } else {
            data.host.to_string()
        };
        let selected_group = data
            .sessions
            .iter()
            .find(|session| Some(session.id) == data.active_session)
            .and_then(|session| match session.group {
                Some(id) => data.groups.iter().position(|g| g.id == id),
                None => groups.len().checked_sub(1),
            })
            .unwrap_or_default();
        Self {
            selected_group,
            id: data.name.as_str().to_owned(),
            name: data.display_name().to_owned(),
            host,
            local: data.host.is_local(),
            groups,
            variants: data.variant_runs,
            extension_views: data.extension_views,
            archive: std::sync::Arc::new(data.archive),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{EnvironmentName, SessionSpec};

    #[test]
    fn active_environment_uses_persisted_id_even_if_renamed() {
        let mut layout = Layout::default();
        let name = EnvironmentName::new("second".to_owned());
        layout.view.active = Some(name.clone());
        let mut second = EnvironmentData::empty(name);
        second.title = Some("Workspace".to_owned());
        let group = second.add_group(PathBuf::from("/work/api"), None);
        second.new_session(
            Some(group),
            SessionSpec {
                name: "Build".to_owned(),
            },
        );
        second.new_session(
            None,
            SessionSpec {
                name: "Explore".to_owned(),
            },
        );
        layout.state.environments = vec![
            EnvironmentData::empty(EnvironmentName::new("first".to_owned())),
            second,
        ];
        let profile = Profile::from(layout);
        assert_eq!(profile.active, 1);
        let selected = &profile.environments[profile.active];
        assert_eq!(selected.name, "Workspace");
        assert!(selected.local);
        assert_eq!(selected.groups.len(), 2);
        assert_eq!(selected.groups[0].sessions[0].title, "Build");
        assert_eq!(selected.groups[1].sessions[0].title, "Explore");
        assert!(selected.groups[1].root.as_os_str().is_empty());
    }

    #[test]
    fn only_resumable_local_chats_use_provider_files() -> Result<(), Box<dyn std::error::Error>> {
        use krad_domain::{AgentPreset, CloudProcess, Host, TerminalNode};
        let root = std::env::temp_dir();
        let mut data = EnvironmentData::empty(EnvironmentName::new("local".into()));
        let group = data.add_group(root.clone(), None);
        let id = data.new_session(Some(group), SessionSpec::default());
        let session = data.session(id).ok_or("missing session")?.clone();
        let mut node: TerminalNode =
            serde_json::from_str(r#"{"id":1,"title":"Chat","kind":"Chat","state":"Idle"}"#)?;
        node.group = Some(group);
        node.harness = Some(AgentPreset::ClaudeCode);
        let source = |data: &EnvironmentData, node: &TerminalNode, path: &Path| {
            Transcript::for_pane(data, &session, node, path)
        };
        assert!(source(&data, &node, &root).is_none());
        node.resume = Some("session-123".parse()?);
        assert!(matches!(
            source(&data, &node, &root),
            Some(Transcript::Claude(_))
        ));
        for harness in [AgentPreset::Codex, AgentPreset::Opencode] {
            node.harness = Some(harness);
            assert!(source(&data, &node, &root).is_none());
        }
        node.harness = Some(AgentPreset::Gateway);
        assert!(
            matches!(source(&data, &node, &root), Some(Transcript::Gateway {root: path, ..}) if path == root)
        );
        assert!(source(&data, &node, Path::new("//wsl.localhost/Debian/repo")).is_none());
        node.cloud = Some(CloudProcess {
            id: "worker".parse()?,
            offset: krad_domain::JournalOffset::default(),
        });
        assert!(source(&data, &node, &root).is_none());
        node.cloud = None;
        data.host = Host::Ssh {
            destination: "example".parse()?,
        };
        assert!(source(&data, &node, &root).is_none());
        Ok(())
    }

    #[test]
    fn empty_layout_has_no_generated_sessions_or_workspaces() {
        let profile = Profile::from(Layout::default());
        assert!(profile.environments.is_empty());
        assert_eq!(profile.active, 0);
    }
}
