pub(crate) const MIN_USER_PID: u32 = 2;

#[cfg(target_os = "linux")]
pub(crate) fn process_identity(pid: u32) -> Option<String> {
    const START_TIME_FIELD_AFTER_COMM: usize = 19;
    if pid < MIN_USER_PID {
        return None;
    }
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let end_comm = stat.rfind(')')?;
    let tail = stat.get(end_comm + 1..)?;
    tail.split_whitespace()
        .nth(START_TIME_FIELD_AFTER_COMM)
        .map(str::to_owned)
}

#[cfg(target_os = "macos")]
pub(crate) fn process_identity(pid: u32) -> Option<String> {
    if pid < MIN_USER_PID {
        return None;
    }
    let output = std::process::Command::new("ps")
        .env("LC_ALL", "C")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let started = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!started.is_empty()).then_some(started)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn process_identity(_pid: u32) -> Option<String> {
    None
}
