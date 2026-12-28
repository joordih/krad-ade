#![cfg(target_os = "macos")]

mod browser_app;
mod files;
mod isolation;
mod keys;
mod mac_app;
mod mach_tx;
mod run;
pub mod scheme;
mod tab;

pub use run::run;

pub(crate) fn note(text: &str) {
    use std::io::Write as _;
    drop(writeln!(std::io::stderr(), "krad-artifact-engine: {text}"));
}
