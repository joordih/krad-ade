use std::process::{Child, Command, ExitStatus};

use agent_client_protocol_schema::v1::TerminalExitStatus;

pub(super) const fn own_group(_command: &mut Command) {}

pub(super) fn kill(child: &mut Child) {
    child.kill().unwrap_or_default();
}

pub(super) fn exit_status(status: ExitStatus) -> TerminalExitStatus {
    let mut exit = TerminalExitStatus::new();
    exit.exit_code = status
        .code()
        .map(|code| u32::from_ne_bytes(code.to_ne_bytes()));
    exit.signal = None;
    exit
}
