use std::io;
use std::process::{Child, Command, Stdio};

#[cfg(target_os = "macos")]
const HOLD: [&str; 2] = ["caffeinate", "-i"];
#[cfg(not(target_os = "macos"))]
const HOLD: [&str; 7] = [
    "systemd-inhibit",
    "--what=idle:sleep",
    "--who=Krad ADE",
    "--why=agents are working",
    "--mode=block",
    "sleep",
    "infinity",
];

pub(super) struct Hold(Child);

impl Hold {
    pub(super) fn take() -> io::Result<Self> {
        let [program, args @ ..] = HOLD;
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(Self)
    }

    pub(super) fn is_kept(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }

    pub(super) fn release(mut self) -> io::Result<()> {
        self.0.kill()?;
        self.0.wait().map(drop)
    }
}
