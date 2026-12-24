use std::path::Path;

use super::{is_env_name, quote, watcher, HostCommand, Program};
use crate::path::remote_path;

const LOGIN_SHELL: &str = r#""${SHELL:-/bin/sh}" -l"#;
const INTERACTIVE_SHELL: &str = r#""${SHELL:-/bin/sh}" -i"#;
const PROFILE_FALLBACK: &str = r#"{ . /etc/profile; [ -r "$HOME/.profile" ] && . "$HOME/.profile"; } >/dev/null 2>&1 </dev/null; :"#;
const SOURCED_STATUS: &str = "sourced=$?";
const SOURCED_OK: &str = r#"[ "$sourced" -eq 0 ]"#;
const PATH_LIST_SEPARATOR: char = ':';
const ENV_PROGRAM: &str = "env";
const CD: &str = "cd";
const AND: &str = " && ";
const THEN: &str = "; ";
const EXEC: &str = "exec";
const SPACE: &str = " ";
const PATH_VAR: &str = "PATH";
const REMOTE_PATH_TAIL: &str = r#""$PATH""#;
const SOURCE: &str = ".";
const REMOVE_FILE: &str = "rm -f";
const QUIET: &str = ">/dev/null 2>&1";
const ASSIGN: char = '=';
const READ_LINE: &str = "IFS= read -r";
const EXPORT: &str = "export";
const OR_EXIT: &str = "|| exit 1";
const REFUSE: &str = "exit 1";

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ScriptContext<'a> {
    pub(crate) login_env: Option<&'a Path>,
}

impl HostCommand {
    fn path_word(&self) -> Option<String> {
        self.path_prefix.as_deref().map(|dir| {
            format!(
                "{PATH_VAR}{ASSIGN}{}{REMOTE_PATH_TAIL}",
                quote(&format!("{}{PATH_LIST_SEPARATOR}", remote_path(dir)))
            )
        })
    }

    fn env_words(&self) -> Option<String> {
        let path_word = self.path_word();
        if self.env.is_empty() && path_word.is_none() {
            return None;
        }
        let mut words = vec![ENV_PROGRAM.to_owned()];
        words.extend(self.env.iter().map(|(key, value)| {
            quote(&format!(
                "{}{ASSIGN}{}",
                key.to_string_lossy(),
                value.to_string_lossy()
            ))
        }));
        words.extend(path_word);
        Some(words.join(SPACE))
    }

    fn program_words(&self, context: ScriptContext<'_>) -> String {
        match &self.program {
            Program::LoginShell if context.login_env.is_some() => INTERACTIVE_SHELL.to_owned(),
            Program::LoginShell => LOGIN_SHELL.to_owned(),
            Program::Named(program) => std::iter::once(quote(&remote_path(Path::new(program))))
                .chain(self.args.iter().map(|word| quote(&word.to_string_lossy())))
                .collect::<Vec<_>>()
                .join(SPACE),
        }
    }

    fn uses_login_env(&self) -> bool {
        self.through_login_shell || matches!(self.program, Program::LoginShell)
    }

    fn env_file_step(&self) -> Option<String> {
        let file = quote(&remote_path(self.env_file.as_deref()?));
        Some(format!(
            "{SOURCE} {file}; {SOURCED_STATUS}; {REMOVE_FILE} {file}; {SOURCED_OK} || exit 1{THEN}"
        ))
    }

    fn login_env_step(&self, context: ScriptContext<'_>) -> Option<String> {
        if !self.uses_login_env() {
            return None;
        }
        match context.login_env {
            Some(snapshot) => Some(format!(
                "{SOURCE} {} {QUIET}{THEN}",
                quote(&remote_path(snapshot))
            )),
            None if matches!(self.program, Program::Named(_)) => {
                Some(format!("{PROFILE_FALLBACK}{THEN}"))
            }
            None => None,
        }
    }

    fn cd_step(&self) -> Option<String> {
        let cwd = self.cwd.as_deref()?;
        Some(format!("{CD} {}{AND}", quote(&remote_path(cwd))))
    }

    fn stdin_env_step(&self) -> Option<String> {
        if self.env_from_stdin.is_empty() {
            return None;
        }
        let names: Vec<_> = self
            .env_from_stdin
            .iter()
            .map(|name| name.to_string_lossy())
            .collect();
        if !names.iter().all(|name| is_env_name(name)) {
            return Some(format!("{REFUSE}{THEN}"));
        }
        let steps: Vec<String> = names
            .iter()
            .map(|name| format!("{READ_LINE} {name} {OR_EXIT}{THEN}{EXPORT} {name}{THEN}"))
            .collect();
        Some(steps.concat())
    }

    pub(crate) fn script_with(&self, context: ScriptContext<'_>) -> String {
        let run = match self.env_words() {
            Some(env) => format!("{env} {}", self.program_words(context)),
            None => self.program_words(context),
        };
        let script: String = [
            self.env_file_step(),
            self.login_env_step(context),
            self.cd_step(),
            Some(format!("{EXEC} {run}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let script = if self.ends_with_stdin {
            watcher::bound_to_stdin(&script)
        } else {
            script
        };
        match self.stdin_env_step() {
            Some(step) => format!("{step}{script}"),
            None => script,
        }
    }

    #[must_use]
    pub fn posix_script(&self) -> String {
        self.script_with(ScriptContext::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn run_in_sh(script: &str) -> std::io::Result<String> {
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .env("SHELL", "/bin/sh")
            .env("PATH", "/usr/bin:/bin")
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    #[test]
    fn a_program_in_a_host_folder_is_named_with_the_host_separator() {
        let command = HostCommand::new(Path::new("/home/me").join("bin").join("tool"));
        assert_eq!(command.posix_script(), "exec '/home/me/bin/tool'");
    }

    #[test]
    fn a_secret_is_read_from_the_first_line_of_stdin_never_written_in_the_script() {
        let mut command = HostCommand::new("tool");
        command
            .env("PUBLIC", "1")
            .read_env_from_stdin("SECRET_TOKEN");
        assert_eq!(
            command.posix_script(),
            "IFS= read -r SECRET_TOKEN || exit 1; export SECRET_TOKEN; exec env 'PUBLIC=1' 'tool'"
        );
        let mut refused = HostCommand::new("tool");
        refused.read_env_from_stdin("A;rm -rf /");
        assert_eq!(refused.posix_script(), "exit 1; exec 'tool'");
    }

    #[cfg(unix)]
    #[test]
    fn the_program_gets_the_secret_and_the_rest_of_stdin() -> std::io::Result<()> {
        use std::io::Write as _;
        let mut command =
            HostCommand::posix_shell(r#"printf '%s|%s|' "$SECRET_TOKEN" "$OTHER_KEY"; cat"#);
        command
            .read_env_from_stdin("SECRET_TOKEN")
            .read_env_from_stdin("OTHER_KEY");
        let mut child = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(command.posix_script())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(b"s3cr3t\nk3y\nrest of input\n")?;
        }
        let output = child.wait_with_output()?;
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "s3cr3t|k3y|rest of input\n"
        );
        Ok(())
    }

    #[test]
    fn a_command_runs_in_its_folder_with_its_env() {
        let mut command = HostCommand::new("git");
        command
            .args(["status", "--porcelain"])
            .current_dir("/home/me/my repo")
            .env("GIT_OPTIONAL_LOCKS", "0");
        assert_eq!(
            command.posix_script(),
            "cd '/home/me/my repo' && exec env 'GIT_OPTIONAL_LOCKS=0' 'git' 'status' '--porcelain'"
        );
    }

    #[test]
    fn a_login_command_sources_the_captured_environment_first() {
        let mut command = HostCommand::new("claude");
        command.arg("--resume").in_login_shell();
        let context = ScriptContext {
            login_env: Some(Path::new("/home/me/.krad-ade/clients/x/login-env")),
        };
        assert_eq!(
            command.script_with(context),
            ". '/home/me/.krad-ade/clients/x/login-env' >/dev/null 2>&1; exec 'claude' '--resume'"
        );
        assert!(command.posix_script().starts_with("{ . /etc/profile;"));
    }

    #[test]
    fn a_terminal_starts_the_users_shell_with_the_captured_environment() {
        let mut command = HostCommand::login_shell();
        command
            .current_dir("/srv/app")
            .env("COLORTERM", "truecolor")
            .prepend_path("/home/me/.krad-ade/0.2.0/bin");
        let context = ScriptContext {
            login_env: Some(Path::new("/e")),
        };
        assert_eq!(
            command.script_with(context),
            r#". '/e' >/dev/null 2>&1; cd '/srv/app' && exec env 'COLORTERM=truecolor' PATH='/home/me/.krad-ade/0.2.0/bin:'"$PATH" "${SHELL:-/bin/sh}" -i"#
        );
        assert!(command
            .posix_script()
            .ends_with(r#""${SHELL:-/bin/sh}" -l"#));
    }

    #[cfg(unix)]
    #[test]
    fn the_path_prefix_survives_a_snapshot_that_sets_path() -> std::io::Result<()> {
        let snapshot = std::env::temp_dir().join(format!("krad-snapshot-{}", std::process::id()));
        std::fs::write(&snapshot, "export PATH='/opt/login/bin:/usr/bin:/bin'\n")?;
        let mut command = HostCommand::new("sh");
        command
            .args(["-c", r#"printf %s "$PATH""#])
            .prepend_path("/home/me/.krad-ade/bin")
            .in_login_shell();
        let script = command.script_with(ScriptContext {
            login_env: Some(&snapshot),
        });
        let path = run_in_sh(&script)?;
        std::fs::remove_file(&snapshot)?;
        assert_eq!(path, "/home/me/.krad-ade/bin:/opt/login/bin:/usr/bin:/bin");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn an_env_file_is_sourced_and_removed_before_the_program_starts() -> std::io::Result<()> {
        let file = std::env::temp_dir().join(format!("krad-env-{}", std::process::id()));
        std::fs::write(
            &file,
            super::super::env_file_text(&[("API_KEY", "it's $secret")])?,
        )?;
        let mut command = HostCommand::new("sh");
        command
            .args(["-c", r#"printf %s "$API_KEY""#])
            .current_dir("/nonexistent-krad-folder")
            .source_env_file(&file);
        run_in_sh(&command.posix_script())?;
        assert!(!file.exists());
        std::fs::write(
            &file,
            super::super::env_file_text(&[("API_KEY", "it's $secret")])?,
        )?;
        command.cwd = None;
        assert_eq!(run_in_sh(&command.posix_script())?, "it's $secret");
        assert!(!file.exists());
        Ok(())
    }
}
