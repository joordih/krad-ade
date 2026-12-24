use krad_domain::wsl_windows_path;
use krad_host::HostLink;
use std::path::{Path, PathBuf};

use crate::transport::process::Runner;

const SHOWN_SEPARATOR: &str = "/";
const DRIVE_MARK: u8 = b':';

#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    Host,
    Wsl { distro: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPaths {
    place: Place,
    agent_cwd: PathBuf,
    app_cwd: PathBuf,
}

fn has_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, DRIVE_MARK, ..] if letter.is_ascii_alphabetic())
}

fn without_uri_slash(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    let drive = text.strip_prefix(SHOWN_SEPARATOR)?;
    has_drive(drive).then(|| Path::new(drive).components().collect())
}

impl AgentPaths {
    #[cfg(test)]
    #[must_use]
    pub fn on_host(cwd: PathBuf) -> Self {
        Self {
            place: Place::Host,
            agent_cwd: cwd.clone(),
            app_cwd: cwd,
        }
    }

    #[must_use]
    pub fn of(runner: &Runner, app_cwd: &Path) -> Self {
        let agent_cwd = PathBuf::from(runner.served_directory(app_cwd));
        let place = match runner {
            Runner::Wsl { distro, .. } => Place::Wsl {
                distro: distro.clone(),
            },
            Runner::Native(_) | Runner::Ssh { .. } | Runner::Cloud(_) => Place::Host,
        };
        Self {
            place,
            agent_cwd,
            app_cwd: app_cwd.to_path_buf(),
        }
    }

    pub(crate) fn agent_cwd(&self) -> &Path {
        &self.agent_cwd
    }

    pub(crate) fn wsl_distro(&self) -> Option<&str> {
        match &self.place {
            Place::Host => None,
            Place::Wsl { distro } => Some(distro),
        }
    }

    pub(crate) fn is_absolute(&self, host: &HostLink, path: &Path) -> bool {
        match self.place {
            Place::Host => path.is_absolute() || (!host.is_local() && path.has_root()),
            Place::Wsl { .. } => path.has_root(),
        }
    }

    fn on_drives(&self) -> bool {
        self.place == Place::Host && has_drive(&self.agent_cwd.to_string_lossy())
    }

    pub(crate) fn opened(&self, path: &Path) -> PathBuf {
        let Place::Wsl { distro } = &self.place else {
            return self
                .on_drives()
                .then(|| without_uri_slash(path))
                .flatten()
                .unwrap_or_else(|| path.to_path_buf());
        };
        match path.strip_prefix(&self.agent_cwd) {
            Ok(inside) => inside
                .components()
                .fold(self.app_cwd.clone(), |opened, part| opened.join(part)),
            Err(_) => wsl_windows_path(distro, &path.to_string_lossy()),
        }
    }

    pub(crate) fn shown(&self, path: &Path) -> String {
        let opened = self.opened(path);
        let inside = path
            .strip_prefix(&self.agent_cwd)
            .or_else(|_| opened.strip_prefix(&self.app_cwd));
        match inside {
            Ok(inside) if !inside.as_os_str().is_empty() => inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join(SHOWN_SEPARATOR),
            _ => opened.to_string_lossy().into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_wsl() -> AgentPaths {
        AgentPaths::of(
            &Runner::Wsl {
                distro: "Ubuntu".to_owned(),
                program: "opencode".to_owned(),
            },
            Path::new(r"\\wsl$\Ubuntu\home\dev\api"),
        )
    }

    #[test]
    fn a_wsl_agent_s_paths_open_under_the_group_s_own_folder() {
        let paths = in_wsl();
        assert_eq!(paths.agent_cwd(), Path::new("/home/dev/api"));
        assert_eq!(
            paths.opened(Path::new("/home/dev/api/src/lib.rs")),
            Path::new(r"\\wsl$\Ubuntu\home\dev\api")
                .join("src")
                .join("lib.rs")
        );
        assert_eq!(
            paths.opened(Path::new("/etc/hosts")),
            PathBuf::from(r"\\wsl.localhost\Ubuntu\etc\hosts")
        );
        assert_eq!(
            paths.opened(Path::new("/mnt/c/Users/dev/spec.md")),
            PathBuf::from(r"C:\Users\dev\spec.md")
        );
    }

    #[test]
    fn a_wsl_agent_s_paths_show_relative_to_its_folder() {
        let paths = in_wsl();
        assert_eq!(
            paths.shown(Path::new("/home/dev/api/src/lib.rs")),
            "src/lib.rs"
        );
        assert_eq!(
            paths.shown(Path::new("/mnt/c/Users/dev/spec.md")),
            r"C:\Users\dev\spec.md"
        );
        assert!(paths.is_absolute(&HostLink::Local, Path::new("/home/dev/api")));
        assert!(!paths.is_absolute(&HostLink::Local, Path::new("src/lib.rs")));
        assert_eq!(paths.wsl_distro(), Some("Ubuntu"));
    }

    #[test]
    fn a_drive_path_written_like_a_uri_shows_relative_to_the_folder() {
        let paths = AgentPaths::on_host(PathBuf::from("C:/work/api"));
        assert_eq!(
            paths.shown(Path::new("/C:/work/api/src/lib.rs")),
            "src/lib.rs"
        );
        assert_eq!(
            paths.opened(Path::new("/C:/work/api/src/lib.rs")),
            Path::new("C:/work/api/src/lib.rs")
        );
        assert_eq!(
            paths.opened(Path::new("/D:/other/b.rs")),
            Path::new("D:/other/b.rs")
        );
        let on_unix = AgentPaths::on_host(PathBuf::from("/w"));
        assert_eq!(on_unix.opened(Path::new("/C:/a.rs")), Path::new("/C:/a.rs"));
    }

    #[test]
    fn an_agent_on_its_host_opens_the_paths_it_names() {
        let paths = AgentPaths::on_host(PathBuf::from("/w"));
        assert_eq!(paths.opened(Path::new("/w/a.rs")), Path::new("/w/a.rs"));
        assert_eq!(paths.shown(Path::new("/w/src/a.rs")), "src/a.rs");
        assert_eq!(paths.shown(Path::new("/elsewhere/b.rs")), "/elsewhere/b.rs");
        assert_eq!(paths.wsl_distro(), None);
    }
}
