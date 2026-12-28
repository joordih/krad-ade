#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    let args = cef::args::Args::new();
    let mut sandbox = cef::sandbox::Sandbox::new();
    sandbox.initialize(args.as_main_args());
    let Ok(program) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let loader = cef::library_loader::LibraryLoader::new(&program, true);
    if !loader.load() {
        return ExitCode::FAILURE;
    }
    cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let mut app = krad_artifact_engine::scheme::HelperApp::new();
    let code = cef::execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    drop(loader);
    drop(sandbox);
    u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
}

#[cfg(not(target_os = "macos"))]
fn main() {}
