use std::ffi::{OsStr, OsString};

const TERMINAL_VAR: &str = "TERM";
const STANDALONE_FLAGS: [&str; 2] = ["--snap", "--scene"];

pub(super) fn adopt() {
    if !is_needed(
        std::env::args_os(),
        std::env::var_os(TERMINAL_VAR).as_deref(),
    ) {
        return;
    }
    for (name, value) in krad_runtime::login_shell_env() {
        std::env::set_var(name, value);
    }
}

fn is_needed(mut args: impl Iterator<Item = OsString>, terminal: Option<&OsStr>) -> bool {
    terminal.is_none() && !args.any(|arg| STANDALONE_FLAGS.iter().any(|flag| arg == *flag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needed(args: &[&str], terminal: Option<&str>) -> bool {
        is_needed(args.iter().map(OsString::from), terminal.map(OsStr::new))
    }

    #[test]
    fn only_a_window_opened_outside_a_terminal_reads_the_login_shell() {
        assert!(needed(&["krad-ade"], None));
        assert!(!needed(&["krad-ade"], Some("xterm-256color")));
        assert!(!needed(&["krad-ade", "--scene", "chat"], None));
    }
}
