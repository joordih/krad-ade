use std::ffi::OsString;
use std::path::{Path, PathBuf};

const PROGRAM: &str = "tailscale.exe";
const INSTALL_DIR: &str = "Tailscale";
const PROGRAM_FILES: [&str; 2] = ["ProgramW6432", "ProgramFiles"];

fn programs_in(lookup: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let installed = PROGRAM_FILES
        .into_iter()
        .filter_map(lookup)
        .map(|folder| Path::new(&folder).join(INSTALL_DIR).join(PROGRAM));
    let mut programs: Vec<PathBuf> = std::iter::once(PathBuf::from(PROGRAM))
        .chain(installed)
        .collect();
    programs.dedup();
    programs
}

pub(super) fn tailscale_programs() -> Vec<PathBuf> {
    programs_in(|name| std::env::var_os(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailscale_is_looked_up_on_the_path_and_then_where_it_installs() {
        let found = programs_in(|_| Some(OsString::from(r"C:\Program Files")));
        assert_eq!(
            found,
            [
                PathBuf::from("tailscale.exe"),
                PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe")
            ]
        );
        assert_eq!(programs_in(|_| None), [PathBuf::from("tailscale.exe")]);
    }
}
