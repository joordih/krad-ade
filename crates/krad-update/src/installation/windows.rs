use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{AfterInstall, Installation};
use crate::error::UpdateError;
use crate::manifest::ReleaseTarget;

const STAGING_DIR: &str = "krad-ade-update";
const SILENT_SETUP_FLAGS: [&str; 5] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/CLOSEAPPLICATIONS",
    "/CURRENTUSER",
];
const DIR_FLAG: &str = "/DIR=";
const LOG_FLAG: &str = "/LOG=";
const SETUP_LOG: &str = "setup.log";
const RELAUNCH_FLAG: &str = "/RELAUNCH=yes";

pub(super) fn locate(exe: &Path, target: ReleaseTarget) -> Option<Installation> {
    Some(Installation {
        root: exe.parent()?.to_path_buf(),
        staging: std::env::temp_dir().join(STAGING_DIR),
        target,
    })
}

pub(super) fn marker_dir(installation: &Installation) -> PathBuf {
    installation.root.clone()
}

pub(super) fn writable_dirs(installation: &Installation) -> Vec<&Path> {
    vec![installation.root.as_path()]
}

pub(super) fn unpack(archive: &Path, _staging: &Path) -> Result<PathBuf, UpdateError> {
    Ok(fs::canonicalize(archive)?)
}

fn flag_with_path(flag: &str, path: &Path) -> OsString {
    let mut flagged = OsString::from(flag);
    flagged.push(path);
    flagged
}

fn setup_args(installation: &Installation, after: AfterInstall) -> Vec<OsString> {
    let mut args: Vec<OsString> = SILENT_SETUP_FLAGS.iter().map(OsString::from).collect();
    args.push(flag_with_path(DIR_FLAG, &installation.root));
    args.push(flag_with_path(
        LOG_FLAG,
        &installation.staging.join(SETUP_LOG),
    ));
    if after == AfterInstall::Relaunch {
        args.push(OsString::from(RELAUNCH_FLAG));
    }
    args
}

pub(super) fn install(
    installation: &Installation,
    payload: &Path,
    after: AfterInstall,
) -> Result<(), UpdateError> {
    Command::new(payload)
        .args(setup_args(installation, after))
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::ReleaseTarget;

    #[test]
    fn the_silent_setup_installs_over_the_app_and_keeps_its_log_with_the_download() {
        let installation = Installation {
            root: PathBuf::from(r"C:\Apps\Krad ADE"),
            staging: PathBuf::from(r"C:\Temp\krad-ade-update"),
            target: ReleaseTarget::WindowsX86_64,
        };
        let args = setup_args(&installation, AfterInstall::Relaunch);
        assert_eq!(
            args[SILENT_SETUP_FLAGS.len()..],
            [
                OsString::from(r"/DIR=C:\Apps\Krad ADE"),
                OsString::from(r"/LOG=C:\Temp\krad-ade-update\setup.log"),
                OsString::from(RELAUNCH_FLAG),
            ]
        );
        assert!(
            !setup_args(&installation, AfterInstall::Exit).contains(&OsString::from(RELAUNCH_FLAG))
        );
    }
}
