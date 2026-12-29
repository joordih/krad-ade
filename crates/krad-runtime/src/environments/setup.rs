use krad_domain::{Layout, RuntimeState};
use krad_protocol::{ErrorCode, Problem, ProblemScope};
use krad_store::{config_dir, LayoutFile, LayoutOpening, OpenedLayout};
use std::path::PathBuf;

#[must_use]
pub fn layout_opening_state(
    OpenedLayout { layout, opening }: OpenedLayout,
    state_file: Option<PathBuf>,
) -> (Layout, EnvironmentsSetup, Vec<Problem>) {
    let readonly = matches!(
        opening,
        LayoutOpening::StateUnreadable { .. } | LayoutOpening::SingleFileFromNewerApp { .. }
    );
    let file = if readonly { None } else { state_file };
    let mut problems = Vec::new();
    match &opening {
        LayoutOpening::Empty | LayoutOpening::Read => {}
        LayoutOpening::Migrated { from, .. } => {
            tracing::info!(
                from,
                "split the layout into state and view files, kept the old one"
            );
        }
        LayoutOpening::MigratedUnsaved { from, error } => {
            tracing::warn!(from, %error, "could not save the split layout; the old file stays");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Unavailable,
                message: format!("Could not save the migrated layout from version {from}: {error}"),
            });
        }
        LayoutOpening::SingleFileFromNewerApp { version } => {
            tracing::warn!(version, "the layout is from a newer app; left untouched");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Invalid,
                message: format!(
                    "The state file came from a newer version ({version}); opened read-only without overwriting it."
                ),
            });
        }
        LayoutOpening::StateSetAside { .. } => {
            tracing::warn!("the state file could not be read; kept it aside and started empty");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Invalid,
                message: "The previous state file was unreadable; set it aside and started empty."
                    .to_owned(),
            });
        }
        LayoutOpening::StateUnreadable { error } => {
            tracing::error!(%error, "could not read the state file; it will not be written");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Unavailable,
                message: format!(
                    "Could not read the state file ({error}); opened read-only without saving changes."
                ),
            });
        }
    }
    let setup = EnvironmentsSetup {
        state: layout.state.clone(),
        file,
    };
    (layout, setup, problems)
}

#[derive(Clone, Debug, Default)]
pub struct EnvironmentsSetup {
    pub state: RuntimeState,
    pub file: Option<PathBuf>,
}

impl EnvironmentsSetup {
    #[must_use]
    pub fn in_config_folder(state: RuntimeState) -> Self {
        Self {
            state,
            file: config_dir().map(|dir| LayoutFile::State.path_in(&dir)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Saving {
    Always,
    AfterClientEdits { armed: bool },
}

impl From<bool> for Saving {
    fn from(after_client_edits: bool) -> Self {
        if after_client_edits {
            Self::AfterClientEdits { armed: false }
        } else {
            Self::Always
        }
    }
}

impl Saving {
    pub(super) fn arm(&mut self) {
        if let Self::AfterClientEdits { armed } = self {
            *armed = true;
        }
    }

    pub(super) fn take_permission(&mut self) -> bool {
        match self {
            Self::Always => true,
            Self::AfterClientEdits { armed } => std::mem::take(armed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_opening_state_disables_writing_and_reports_problems_on_unreadable_or_newer_state() {
        let path = Some(PathBuf::from("/tmp/state.json"));
        let (_, newer_setup, newer_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::SingleFileFromNewerApp { version: 99 },
            },
            path.clone(),
        );
        assert_eq!(newer_setup.file, None);
        assert_eq!(newer_problems.len(), 1);
        assert_eq!(newer_problems[0].code, ErrorCode::Invalid);

        let (_, unreadable_setup, unreadable_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::StateUnreadable {
                    error: std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "permission denied",
                    ),
                },
            },
            path.clone(),
        );
        assert_eq!(unreadable_setup.file, None);
        assert_eq!(unreadable_problems.len(), 1);
        assert_eq!(unreadable_problems[0].code, ErrorCode::Unavailable);

        let (_, read_setup, read_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::Read,
            },
            path.clone(),
        );
        assert_eq!(read_setup.file, path);
        assert_eq!(read_problems, []);
    }
}
