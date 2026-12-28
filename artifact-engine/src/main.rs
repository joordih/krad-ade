#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    krad_artifact_engine::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
