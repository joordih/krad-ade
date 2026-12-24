use krad_domain::{
    wsl_home_exec_args, WslDistro, POSIX_SHELL, POSIX_SHELL_COMMAND_FLAG, WSL_PROGRAM,
};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use crate::error::HostError;
use crate::local::hide_console_window;
use crate::machine::MachineChannel;
use crate::run::local_output_within;

const UTF8_VARIABLE: &str = "WSL_UTF8";
const UTF8_ON: &str = "1";
const LIST_ARGS: [&str; 2] = ["--list", "--quiet"];
const LIST_TIMEOUT: Duration = Duration::from_secs(10);
const FOLDER_TIMEOUT: Duration = Duration::from_secs(30);
const WITHOUT_A_SHELL: [&str; 2] = ["docker-desktop", "docker-desktop-data"];
const FIND_FOLDER: &str = r#"case "$1" in
"~") d=$HOME ;;
"~/"*) d=$HOME/${1#??} ;;
/*) d=$1 ;;
*) echo "Enter an absolute folder path, or one that starts with ~/" >&2; exit 1 ;;
esac
cd -- "$d" 2>/dev/null || { echo "Cannot open the folder $d in WSL" >&2; exit 1; }
pwd -P"#;
const SHELL_WITHOUT_A_TERMINAL: &str = "command -v setsid >/dev/null 2>&1 || exec sh; exec 3<&0; setsid sh <&3 3<&- & exec 3<&-; wait $!";

pub(crate) fn wsl_channel(distro: &WslDistro) -> MachineChannel {
    let mut args = wsl_home_exec_args(distro);
    args.extend([POSIX_SHELL_COMMAND_FLAG, SHELL_WITHOUT_A_TERMINAL].map(str::to_owned));
    MachineChannel {
        program: WSL_PROGRAM.to_owned(),
        args,
        env: vec![(UTF8_VARIABLE.to_owned(), UTF8_ON.to_owned())],
    }
}

/// # Errors
///
/// Fails when `wsl.exe` cannot be started or does not answer in time.
pub fn wsl_distros() -> Result<Vec<WslDistro>, HostError> {
    if !cfg!(windows) {
        return Ok(Vec::new());
    }
    let mut command = Command::new(WSL_PROGRAM);
    command.args(LIST_ARGS).env(UTF8_VARIABLE, UTF8_ON);
    hide_console_window(&mut command);
    let output = local_output_within(command, LIST_TIMEOUT)?;
    if !output.status.success() {
        return Ok(Vec::new());
    }
    Ok(listed(&String::from_utf8_lossy(&output.stdout)))
}

fn listed(printed: &str) -> Vec<WslDistro> {
    printed
        .lines()
        .filter_map(|line| line.parse::<WslDistro>().ok())
        .filter(|distro| !WITHOUT_A_SHELL.contains(&distro.as_str()))
        .collect()
}

/// # Errors
///
/// Fails when the distribution does not start or has no such folder.
pub fn wsl_folder(distro: &WslDistro, path: &str) -> Result<PathBuf, HostError> {
    let mut command = Command::new(WSL_PROGRAM);
    command
        .args(wsl_home_exec_args(distro))
        .args([POSIX_SHELL_COMMAND_FLAG, FIND_FOLDER, POSIX_SHELL, path])
        .env(UTF8_VARIABLE, UTF8_ON);
    hide_console_window(&mut command);
    found(&local_output_within(command, FOLDER_TIMEOUT)?)
}

fn found(output: &Output) -> Result<PathBuf, HostError> {
    let printed = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        return Ok(PathBuf::from(printed.trim_end_matches(['\r', '\n'])));
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let reason = [errors.trim(), printed.trim()]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    Err(HostError::Remote {
        program: WSL_PROGRAM.to_owned(),
        status: output.status.code(),
        stderr: reason.to_owned(),
    })
}

#[cfg(test)]
mod tests;
