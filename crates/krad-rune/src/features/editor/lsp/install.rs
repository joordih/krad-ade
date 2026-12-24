use super::{scoped::Key, LanguageServers, LanguageSetup, Slot};
use crate::ui::Load;
use krad_domain::HostPlatform;
use krad_extensions::{MissingServerRuntime, ServerPlan};
use krad_host::HostLink;
use rune::Tx;
use std::path::{Path, PathBuf};

const NOT_AVAILABLE: &str = "No language server is available for this file";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Missing {
    pub(super) message: String,
    pub(super) offer: Option<String>,
}

fn place(link: &HostLink) -> String {
    if link.is_local() {
        String::new()
    } else {
        format!(" on {}", link.host())
    }
}

impl Missing {
    pub(super) fn runtime(
        plan: &ServerPlan,
        runtime: &MissingServerRuntime,
        link: &HostLink,
    ) -> Self {
        Self {
            message: format!(
                "{} needs {}, which is not installed{}",
                plan.package,
                runtime.name,
                place(link)
            ),
            offer: runtime
                .installable
                .then(|| format!("Install {} and {}", runtime.name, plan.package)),
        }
    }

    pub(super) fn server(plan: &ServerPlan, link: &HostLink) -> Self {
        Self {
            message: format!("{} is not installed{}", plan.package, place(link)),
            offer: Some(format!("Install {}", plan.package)),
        }
    }
}

pub(super) fn platform(link: &HostLink) -> Option<HostPlatform> {
    match link {
        HostLink::Local => None,
        HostLink::Remote(host) => host.platform(),
    }
}

#[derive(Default)]
pub(super) struct Install {
    plan: Option<Key>,
    work: Load<()>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::features::editor) enum Notice {
    Missing {
        message: String,
        offer: Option<String>,
    },
    Installing(String),
    Failed(String),
}

fn install(setup: &LanguageSetup, folder: &Path, file: &Path) -> Result<(), String> {
    let mut tools = setup.tools()?;
    let mut offline = None;
    if tools.registry_is_stale() {
        match tools.refreshed_registry() {
            Ok(registry) => tools = tools.with_registry(registry),
            Err(error) => offline = Some(error.to_string()),
        }
    }
    let plan = tools
        .catalog()
        .for_path(file)
        .and_then(|language| tools.plan(language))
        .ok_or(NOT_AVAILABLE)?;
    let (link, chosen) = (&setup.link, &setup.server_runtimes);
    let platform = platform(link);
    for _ in &plan.server_runtimes {
        let Some(missing) = tools.missing_server_runtime_on(link, platform, &plan, chosen) else {
            break;
        };
        if !missing.installable {
            return Err(Missing::runtime(&plan, &missing, link).message);
        }
        tools
            .install_server_runtime_on(link, platform, &missing.id, chosen)
            .map_err(|error| error.to_string())?;
    }
    if tools
        .locate_on(link, platform, &plan, folder, chosen)
        .is_some()
    {
        return Ok(());
    }
    tools
        .install_on(link, platform, &plan, folder, chosen)
        .map(drop)
        .map_err(|error| match offline {
            Some(refresh) => {
                format!("{error} (the package list could not be refreshed: {refresh})")
            }
            None => error.to_string(),
        })
}

impl LanguageServers {
    fn plan_of(&self, path: &Path) -> Option<&Key> {
        Some(&self.documents.get(path)?.target.as_ref()?.plan)
    }

    pub(in crate::features::editor) fn notice_for(&self, path: &Path) -> Option<Notice> {
        let plan = self.plan_of(path)?;
        if self.dismissed.contains(&plan.server.package) {
            return None;
        }
        if self.install.plan.as_ref() == Some(plan) {
            match &self.install.work {
                Load::Pending(_) => return Some(Notice::Installing(plan.server.package.clone())),
                Load::Failed(reason) => return Some(Notice::Failed(reason.clone())),
                Load::Idle | Load::Ready(()) => {}
            }
        }
        match self.slots.get(plan)? {
            Slot::Unavailable(missing) => Some(Notice::Missing {
                message: missing.message.clone(),
                offer: if matches!(self.install.work, Load::Pending(_)) {
                    None
                } else {
                    missing.offer.clone()
                },
            }),
            Slot::Failed(reason) => Some(Notice::Failed(reason.clone())),
            Slot::Starting { .. } | Slot::Running { .. } => None,
        }
    }

    pub(in crate::features::editor) fn dismiss_notice(&mut self, path: &Path) {
        if let Some(plan) = self.plan_of(path) {
            self.dismissed.insert(plan.server.package.clone());
        }
    }

    pub(in crate::features::editor) fn install_for(&mut self, root: &Path, path: &Path) {
        if matches!(self.install.work, Load::Pending(_)) {
            return;
        }
        let (Some(setup), Some(plan)) = (self.setup.clone(), self.plan_of(path).cloned()) else {
            return;
        };
        let folder = plan
            .scope
            .as_ref()
            .map_or_else(|| root.to_owned(), krad_domain::ToolchainScope::folder);
        let file: PathBuf = path.to_owned();
        self.install.plan = Some(plan);
        self.install
            .work
            .start(move || install(&setup, &folder, &file));
    }

    pub(in crate::features::editor) fn retry(&mut self, root: &Path, path: &Path) {
        let Some(plan) = self.plan_of(path).cloned() else {
            return;
        };
        if self.install.plan.as_ref() == Some(&plan) {
            if matches!(self.install.work, Load::Failed(_)) {
                self.install_for(root, path);
                return;
            }
            self.install = Install::default();
        }
        if matches!(self.slots.get(&plan), Some(Slot::Failed(_))) {
            self.slots.remove(&plan);
            self.documents.retain(|_, document| {
                document
                    .target
                    .as_ref()
                    .is_none_or(|target| target.plan != plan)
            });
        }
    }

    pub(super) fn poll_install(&mut self, tx: &mut Tx) -> bool {
        if !self.install.work.poll(tx) {
            return false;
        }
        if matches!(self.install.work, Load::Ready(())) {
            self.install = Install::default();
            self.restart_tools();
        }
        true
    }

    fn restart_tools(&mut self) {
        let Some(setup) = self.setup.clone() else {
            return;
        };
        self.leave_project();
        self.tools = Load::Idle;
        self.tools.start(move || setup.load());
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{deliver, rust_plan, starting, Folder},
        Document, Event, Life, Target,
    };
    use super::*;
    use std::time::{Duration, Instant};

    const FILE: &str = "src/main.rs";

    fn waiting() -> Result<(LanguageServers, Key), String> {
        let plan = rust_plan(&std::env::temp_dir())?;
        let mut servers = LanguageServers::default();
        starting(&mut servers, &plan);
        servers.documents.insert(
            FILE.into(),
            Document {
                target: Some(Target {
                    plan: plan.clone(),
                    language: "rust".into(),
                }),
                life: Life::Closed,
            },
        );
        Ok((servers, plan))
    }

    #[test]
    fn a_missing_server_is_offered_until_it_is_dismissed() -> Result<(), String> {
        let (mut servers, plan) = waiting()?;
        let file = Path::new(FILE);
        assert_eq!(servers.notice_for(file), None);
        let start = servers.last_start;
        let missing = Missing::server(&plan.server, &HostLink::Local);
        deliver(&mut servers, &plan, start, Event::Unavailable(missing));
        servers.receive();
        assert_eq!(
            servers.notice_for(file),
            Some(Notice::Missing {
                message: "rust-analyzer is not installed".into(),
                offer: Some("Install rust-analyzer".into()),
            })
        );
        servers.dismiss_notice(file);
        assert_eq!(servers.notice_for(file), None);
        Ok(())
    }

    #[test]
    fn a_missing_runtime_is_offered_only_when_krad_can_install_it() -> Result<(), String> {
        let plan = rust_plan(&std::env::temp_dir())?;
        let mut runtime = MissingServerRuntime {
            id: krad_domain::ServerRuntimeId::new("rust"),
            name: "Rust".into(),
            installable: true,
            needs: None,
            outdated: false,
        };
        let missing = Missing::runtime(&plan.server, &runtime, &HostLink::Local);
        assert_eq!(
            missing.message,
            "rust-analyzer needs Rust, which is not installed"
        );
        assert_eq!(
            missing.offer.as_deref(),
            Some("Install Rust and rust-analyzer")
        );
        runtime.installable = false;
        assert_eq!(
            Missing::runtime(&plan.server, &runtime, &HostLink::Local).offer,
            None
        );
        Ok(())
    }

    #[test]
    fn retrying_a_stopped_server_starts_the_file_again() -> Result<(), String> {
        let (mut servers, plan) = waiting()?;
        let start = servers.last_start;
        deliver(&mut servers, &plan, start, Event::Failed("stopped".into()));
        servers.receive();
        let file = Path::new(FILE);
        assert_eq!(
            servers.notice_for(file),
            Some(Notice::Failed("stopped".into()))
        );
        servers.retry(&std::env::temp_dir(), file);
        assert!(servers.slots.is_empty() && servers.documents.is_empty());
        Ok(())
    }

    #[test]
    fn trying_again_after_a_failed_install_installs_again() -> Result<(), String> {
        let (mut servers, plan) = waiting()?;
        let folder = Folder::create().map_err(|error| error.to_string())?;
        let registry = folder.0.join("languages").join("registry");
        std::fs::create_dir_all(&registry).map_err(|error| error.to_string())?;
        std::fs::write(
            registry.join("registry.json"),
            r#"[{"name":"dummy","languages":["Dummy"],"source":{"id":"pkg:npm/dummy@1.0.0"},"bin":{"dummy":"npm:dummy"}}]"#,
        )
        .map_err(|error| error.to_string())?;
        servers.setup = Some(LanguageSetup::local(
            "local",
            &folder.0,
            &folder.0,
            &krad_domain::Settings::default(),
        ));
        servers.install.plan = Some(plan.clone());
        servers.install.work = Load::Failed("failed".into());
        let file = Path::new(FILE);
        servers.retry(&folder.0, file);
        assert_eq!(servers.install.plan, Some(plan));
        assert!(matches!(servers.install.work, Load::Pending(_)));
        let mut tx = Tx::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(servers.install.work, Load::Pending(_)) && Instant::now() < deadline {
            servers.install.work.poll(&mut tx);
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    #[test]
    fn another_install_hides_the_offer() -> Result<(), String> {
        let (mut servers, plan) = waiting()?;
        let start = servers.last_start;
        let missing = Missing::server(&plan.server, &HostLink::Local);
        deliver(&mut servers, &plan, start, Event::Unavailable(missing));
        servers.receive();
        let file = Path::new(FILE);
        assert_eq!(
            servers.notice_for(file),
            Some(Notice::Missing {
                message: "rust-analyzer is not installed".into(),
                offer: Some("Install rust-analyzer".into()),
            })
        );
        let mut other = plan.clone();
        other.server.package = "other".into();
        let (_, receiver) = std::sync::mpsc::channel();
        servers.install = Install {
            plan: Some(other),
            work: Load::Pending(receiver),
        };
        assert_eq!(
            servers.notice_for(file),
            Some(Notice::Missing {
                message: "rust-analyzer is not installed".into(),
                offer: None,
            })
        );
        Ok(())
    }
}
