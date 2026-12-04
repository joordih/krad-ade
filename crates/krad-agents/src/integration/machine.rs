use krad_domain::IntegrationAgent;
use std::path::{Path, PathBuf};

const HOME: &str = "HOME";
const USER_PROFILE: &str = "USERPROFILE";
const PATH: &str = "PATH";
const CLAUDE_CONFIG_DIR: &str = "CLAUDE_CONFIG_DIR";
const CODEX_HOME: &str = "CODEX_HOME";
const XDG_CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const CLAUDE_HOME: &str = ".claude";
const CODEX_FOLDER: &str = ".codex";
const CONFIG_FOLDER: &str = ".config";
const OPENCODE_FOLDER: &str = "opencode";
const GIT_MARKER: &str = ".git";
const EXECUTABLE_EXTENSION: &str = "exe";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Machine {
    pub(crate) home: Option<PathBuf>,
    pub(crate) claude_config: Option<PathBuf>,
    pub(crate) codex_home: Option<PathBuf>,
    pub(crate) config_home: Option<PathBuf>,
    pub(crate) path: Vec<PathBuf>,
    pub(crate) here: Option<PathBuf>,
}

impl Machine {
    pub(crate) fn current() -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        Self {
            home: var(HOME).or_else(|| var(USER_PROFILE)),
            claude_config: var(CLAUDE_CONFIG_DIR),
            codex_home: var(CODEX_HOME),
            config_home: var(XDG_CONFIG_HOME),
            path: std::env::var_os(PATH)
                .map_or_default(|path| std::env::split_paths(&path).collect()),
            here: std::env::current_dir().ok(),
        }
    }

    pub(crate) fn detects(&self, agent: IntegrationAgent) -> bool {
        self.config_folder(agent)
            .is_some_and(|folder| folder.is_dir())
            || self.on_path(agent.name())
    }

    fn config_folder(&self, agent: IntegrationAgent) -> Option<PathBuf> {
        match agent {
            IntegrationAgent::Claude => self
                .claude_config
                .clone()
                .or_else(|| self.home.as_ref().map(|home| home.join(CLAUDE_HOME))),
            IntegrationAgent::Codex => self
                .codex_home
                .clone()
                .or_else(|| self.home.as_ref().map(|home| home.join(CODEX_FOLDER))),
            IntegrationAgent::Opencode => self
                .config_home
                .clone()
                .or_else(|| self.home.as_ref().map(|home| home.join(CONFIG_FOLDER)))
                .map(|config| config.join(OPENCODE_FOLDER)),
        }
    }

    fn on_path(&self, program: &str) -> bool {
        self.path.iter().any(|folder| {
            let plain = folder.join(program);
            plain.is_file() || plain.with_extension(EXECUTABLE_EXTENSION).is_file()
        })
    }

    pub(crate) fn repository(&self) -> Option<PathBuf> {
        self.here
            .as_deref()
            .and_then(|here| here.ancestors().find(|folder| holds_git(folder)))
            .map(Path::to_path_buf)
    }
}

fn holds_git(folder: &Path) -> bool {
    folder.join(GIT_MARKER).exists()
}
