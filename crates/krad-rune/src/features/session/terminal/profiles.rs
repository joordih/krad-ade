use krad_runtime::{TerminalLaunch, TerminalPlace};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Profile {
    name: &'static str,
    executable: &'static str,
}

static INSTALLED: OnceLock<Vec<Profile>> = OnceLock::new();

pub(crate) fn detect_profiles() {
    INSTALLED.get_or_init(discover);
}

pub(crate) fn profiles() -> &'static [Profile] {
    INSTALLED.get().map_or(&[], Vec::as_slice)
}

impl Profile {
    pub(crate) fn name(self) -> &'static str {
        self.name
    }

    pub(super) fn launch(self, cwd: PathBuf) -> Result<TerminalLaunch, String> {
        let program = executable(self.executable)
            .ok_or_else(|| format!("{} is no longer installed.", self.name))?;
        Ok(TerminalLaunch {
            program,
            args: Vec::new(),
            cwd: Some(cwd),
            vars: Vec::new(),
            place: TerminalPlace::Here,
            harness: None,
            prefill: Vec::new(),
            typed: None,
            tap: None,
        })
    }
}

#[cfg(unix)]
fn executable(file: &str) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    const EXECUTE_BITS: u32 = 0o111;
    let path = std::path::Path::new(file);
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & EXECUTE_BITS != 0)
        .then(|| file.to_owned())
}

#[cfg(unix)]
fn discover() -> Vec<Profile> {
    const SHELLS: &[(&str, &[&str])] = &[
        (
            "bash",
            &[
                "/bin/bash",
                "/usr/bin/bash",
                "/opt/homebrew/bin/bash",
                "/usr/local/bin/bash",
            ],
        ),
        (
            "zsh",
            &[
                "/bin/zsh",
                "/usr/bin/zsh",
                "/opt/homebrew/bin/zsh",
                "/usr/local/bin/zsh",
            ],
        ),
        (
            "fish",
            &[
                "/opt/homebrew/bin/fish",
                "/usr/local/bin/fish",
                "/usr/bin/fish",
            ],
        ),
        ("sh", &["/bin/sh", "/usr/bin/sh"]),
    ];
    SHELLS
        .iter()
        .filter_map(|&(name, paths)| {
            let executable = paths.iter().copied().find(|p| executable(p).is_some())?;
            Some(Profile { name, executable })
        })
        .collect()
}

#[cfg(windows)]
fn executable(file: &str) -> Option<String> {
    let root = PathBuf::from(std::env::var_os("SystemRoot")?);
    let path = root.join("System32").join(file);
    if !path.is_absolute() || !path.is_file() {
        return None;
    }
    path.into_os_string().into_string().ok()
}

#[cfg(windows)]
fn discover() -> Vec<Profile> {
    [
        ("PowerShell", "WindowsPowerShell\\v1.0\\powershell.exe"),
        ("Command Prompt", "cmd.exe"),
    ]
    .into_iter()
    .filter_map(|(name, file)| {
        executable(file)?;
        Some(Profile {
            name,
            executable: file,
        })
    })
    .collect()
}
