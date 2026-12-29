use std::path::PathBuf;

const PROGRAMS: [&str; 4] = [
    "tailscale",
    "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
    "/opt/homebrew/bin/tailscale",
    "/usr/local/bin/tailscale",
];

pub(super) fn tailscale_programs() -> Vec<PathBuf> {
    PROGRAMS.map(PathBuf::from).to_vec()
}
