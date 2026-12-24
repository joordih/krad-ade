use crate::features::editor::{toolchains::Search, LanguageSetup};
use krad_domain::{
    EffectiveToolchain, GroupActivation, Host, ProjectFolder, Settings, ToolchainScope,
};
use krad_extensions::activation_lines;
use std::{
    path::Path,
    sync::mpsc::{channel, Receiver, TryRecvError},
};

const POSIX_SHELLS: [&str; 8] = ["sh", "bash", "zsh", "dash", "ksh", "mksh", "ash", "yash"];

pub(crate) fn can_activate(root: &Path) -> bool {
    std::env::var_os("SHELL").is_some_and(|s| supported(Path::new(&s), root))
}

pub(super) fn supported(shell: &Path, root: &Path) -> bool {
    cfg!(unix)
        && root.is_absolute()
        && krad_domain::parse_wsl_path(root).is_none()
        && shell
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| POSIX_SHELLS.contains(&name))
}

fn commands(setup: &LanguageSetup) -> Result<Vec<u8>, String> {
    let root = &setup.project.1;
    let search = Search {
        tools: setup.load()?,
        config: setup.config_dir.clone(),
        timeout: setup.timeout,
        link: setup.link.clone(),
    };
    let mut bytes = Vec::new();
    for family in search.tools.all_toolchain_families() {
        if family.activation.is_empty()
            || !family
                .markers
                .iter()
                .any(|marker| root.join(marker).exists())
        {
            continue;
        }
        let scope = ToolchainScope {
            host: Host::Local,
            group_root: root.clone(),
            project_folder: ProjectFolder::root(),
            family: family.id.clone(),
        };
        let options = search.options(scope, None)?;
        let effective = EffectiveToolchain::resolve(&options.selection, &options.candidates);
        if let Some(toolchain) = effective.toolchain() {
            for line in activation_lines(family, toolchain) {
                if line.is_empty() || line.chars().any(char::is_control) {
                    continue;
                }
                bytes.extend_from_slice(line.as_bytes());
                bytes.push(b'\r');
            }
        }
    }
    Ok(bytes)
}

#[derive(Default)]
pub(super) struct Pending(Option<Receiver<Vec<u8>>>);

impl Pending {
    pub(super) fn start(
        target: &super::Target,
        dir: &Path,
        activation: GroupActivation,
        settings: &Settings,
    ) -> Self {
        if activation.resolve(settings.toolchain_activation).is_off() {
            return Self::default();
        }
        if !can_activate(&target.root) {
            return Self::default();
        }
        let setup =
            LanguageSetup::local(target.key.environment.as_str(), &target.root, dir, settings);
        let (sender, receiver) = channel();
        let worker = std::thread::Builder::new()
            .name("rune-shell-tools".into())
            .spawn(move || {
                if let Ok(bytes) = commands(&setup) {
                    let _ = sender.send(bytes);
                }
            });
        Self(worker.ok().map(|_| receiver))
    }

    pub(super) fn cancel(&mut self) {
        self.0 = None;
    }
    pub(super) fn take(&mut self) -> Option<Vec<u8>> {
        let result = self.0.as_ref()?.try_recv();
        if matches!(result, Err(TryRecvError::Empty)) {
            return None;
        }
        self.cancel();
        result.ok().filter(|bytes| !bytes.is_empty())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::super::{start, Target, Watch};
    use super::{supported, Pending};
    use crate::{
        features::palette::TestProject,
        features::session::terminal::{Action, Model},
    };
    use krad_client::InProcess;
    use krad_domain::{EnvironmentData, EnvironmentName, GroupActivation, SessionSpec, Settings};
    use krad_protocol::AgentRef;
    use std::{
        fs,
        path::Path,
        time::{Duration, Instant},
    };

    type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

    fn wait(watch: &mut Watch, path: &Path) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if watch.step()? {
                return Err("Shell stopped".into());
            }
            if let Ok(text) = fs::read_to_string(path) {
                if !text.is_empty() {
                    return Ok(text);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!("Missing {}", path.display()).into())
    }

    #[test]
    fn chosen_profile_runs_directly_in_project_and_cannot_replace_a_live_shell() -> Result<()> {
        use crate::features::session::terminal::{detect_profiles, profiles};
        detect_profiles();
        let profile = profiles()
            .iter()
            .find(|p| p.name() == "sh")
            .ok_or("missing sh")?;
        let dir = TestProject::new("shell profiles", &["project.txt"])?;
        let root = dir.0.canonicalize()?;
        let launch = profile.launch(root.clone())?;
        assert!(launch.typed.is_none() && launch.args.is_empty());
        assert_eq!(launch.cwd.as_ref(), Some(&root));
        assert!(Path::new(&launch.program).is_absolute());
        let mut data = EnvironmentData::empty(EnvironmentName::new("test".into()));
        let group = data.add_group(root.clone(), None);
        let session = data.new_session(Some(group), SessionSpec::default());
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(data);
        let client = InProcess::new(krad_runtime::Runtime::start(setup)?);
        let (_, terminal) =
            crate::runtime::mutations::add_terminal(&client, "test", &root, session, None)?;
        let target = Target {
            host: krad_domain::Host::Local,
            key: AgentRef {
                environment: EnvironmentName::new("test".into()),
                terminal,
            },
            session,
            root: root.clone(),
        };
        let mut model = Model::default();
        let query = model.sync_target(Some(target)).ok_or("already attached")?;
        let mut watch = start(&client, query).ok_or("missing shell")?;
        watch.act(Action::Profile(*profile))?;
        assert!(watch.act(Action::Profile(*profile)).is_err());
        watch.act(Action::Write(b"echo $0 > shell-name\r".to_vec()))?;
        let actual = wait(&mut watch, &root.join("shell-name"))?;
        assert_eq!(
            Path::new(actual.trim()).file_name(),
            Some(std::ffi::OsStr::new("sh"))
        );
        Ok(())
    }

    #[test]
    fn only_new_untouched_shells_activate_the_project_environment() -> Result<()> {
        let dir = TestProject::new(
            "shell tools",
            &[
                "project/pyproject.toml",
                "project/.venv/pyvenv.cfg",
                "project/.venv/bin/python",
            ],
        )?;
        let root = dir.0.join("project").canonicalize()?;
        assert!(!supported(Path::new("/bin/fish"), &root));
        assert!(!supported(Path::new("/bin/sh"), Path::new("relative")));
        fs::write(root.join("pyproject.toml"), "")?;
        fs::write(
            root.join(".venv/bin/activate"),
            "export RUNE_SHELL_TEST=active\necho started >> activation-log\n",
        )?;
        let mut data = EnvironmentData::empty(EnvironmentName::new("test".into()));
        let group = data.add_group(root.clone(), None);
        data.groups[0].activation = GroupActivation::On;
        let session = data.new_session(Some(group), SessionSpec::default());
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(data);
        let client = InProcess::new(krad_runtime::Runtime::start(setup)?);
        let (_, terminal) =
            crate::runtime::mutations::add_terminal(&client, "test", &root, session, None)?;
        let target = Target {
            host: krad_domain::Host::Local,
            key: AgentRef {
                environment: EnvironmentName::new("test".into()),
                terminal,
            },
            session,
            root: root.clone(),
        };
        for mode in [GroupActivation::Off, GroupActivation::Inherit] {
            assert!(Pending::start(&target, &dir.0, mode, &Settings::default())
                .0
                .is_none());
        }
        if !std::env::var_os("SHELL").is_some_and(|s| supported(Path::new(&s), &root)) {
            return Ok(());
        }
        let mut model = Model::default();
        for initial in [true, false] {
            let mut query = model
                .sync_target(Some(target.clone()))
                .ok_or("already attached")?;
            query.profile_dir = Some(dir.0.clone());
            let mut watch = start(&client, query).ok_or("missing shell")?;
            let input = model.input.as_ref().ok_or("missing input")?;
            assert!(watch.activation.0.is_none());
            if initial {
                input.send(Action::Start)?;
                assert_eq!(wait(&mut watch, &root.join("activation-log"))?, "started\n");
            } else {
                let (send, recv) = std::sync::mpsc::channel();
                watch.activation = Pending(Some(recv));
                send.send(b"echo unwanted >> activation-log\r".to_vec())?;
                input.send(Action::Write(b"echo $RUNE_SHELL_TEST > result\r".to_vec()))?;
                assert_eq!(wait(&mut watch, &root.join("result"))?, "active\n");
                assert!(watch.activation.0.is_none());
                assert_eq!(
                    fs::read_to_string(root.join("activation-log"))?,
                    "started\n"
                );
            }
            model.disconnect();
        }
        Ok(())
    }
}
