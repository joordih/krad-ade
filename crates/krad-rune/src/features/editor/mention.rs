use super::Model;
use crate::{features::drafts, ui::Load};
use krad_host::HostLink;
use std::{
    collections::BTreeSet,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    File { line: Option<usize> },
    Folder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Found {
    One(PathBuf),
    Several,
    Nothing,
}

struct Mention {
    root: PathBuf,
    path: PathBuf,
    target: Target,
}

#[derive(Default)]
pub(super) struct Mentions {
    asked: Option<Mention>,
    search: Load<Found>,
    choice: Option<String>,
}

fn ending_with(files: &[PathBuf], wanted: &Path, target: Target) -> Found {
    let matches: BTreeSet<&Path> = match target {
        Target::File { .. } => files
            .iter()
            .map(PathBuf::as_path)
            .filter(|file| file.ends_with(wanted))
            .collect(),
        Target::Folder => files
            .iter()
            .flat_map(|file| file.ancestors().skip(1))
            .filter(|folder| folder.ends_with(wanted))
            .collect(),
    };
    let mut matches = matches.into_iter();
    match (matches.next(), matches.next()) {
        (Some(only), None) => Found::One(only.to_owned()),
        (Some(_), Some(_)) => Found::Several,
        (None, _) => Found::Nothing,
    }
}

fn find(link: &HostLink, root: &Path, path: &Path, target: Target) -> Result<Found, String> {
    if link.exists(&root.join(path)) {
        return Ok(Found::One(path.to_owned()));
    }
    let mut files = Vec::new();
    krad_repo::visit_project_files(link, root, |file| {
        files.push(file);
        ControlFlow::Continue(())
    })
    .map_err(|error| error.to_string())?;
    Ok(ending_with(&files, path, target))
}

fn shown(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

impl Model {
    pub(crate) fn open_mention(&mut self, root: &Path, path: PathBuf, target: Target) {
        self.mentions = Mentions {
            asked: Some(Mention {
                root: root.to_owned(),
                path,
                target,
            }),
            ..Mentions::default()
        };
    }

    pub(crate) fn poll_mention(
        &mut self,
        link: Option<HostLink>,
        drafts: &drafts::Model,
        tx: &mut rune::Tx,
    ) -> bool {
        if matches!(self.mentions.search, Load::Idle) {
            if let (Some(link), Some(asked)) = (link, &self.mentions.asked) {
                let (root, path, target) = (asked.root.clone(), asked.path.clone(), asked.target);
                self.mentions
                    .search
                    .start(move || find(&link, &root, &path, target));
            }
        }
        self.finish_mention(drafts, tx)
    }

    pub(crate) fn forget_mention(&mut self) {
        self.mentions = Mentions::default();
    }

    pub(crate) fn take_mention_choice(&mut self) -> Option<String> {
        self.mentions.choice.take()
    }

    fn finish_mention(&mut self, drafts: &drafts::Model, tx: &mut rune::Tx) -> bool {
        self.mentions.search.poll(tx);
        if matches!(self.mentions.search, Load::Idle | Load::Pending(_)) {
            return false;
        }
        let found = std::mem::take(&mut self.mentions.search);
        let Some(Mention { root, path, target }) = self.mentions.asked.take() else {
            return false;
        };
        if root != self.root {
            return false;
        }
        let path = match found {
            Load::Ready(Found::One(found)) => found,
            Load::Ready(Found::Several) => {
                self.mentions.choice = Some(shown(&path));
                return true;
            }
            _ => path,
        };
        match target {
            Target::File { line } => self.open_project_line(&root, path, line, drafts),
            Target::Folder => self.open_project_folder(&root, &path),
        }
        tx.request_poll();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: Target = Target::File { line: None };

    fn files() -> Vec<PathBuf> {
        [
            "crates/host/src/wsl.rs",
            "crates/host/src/lib.rs",
            "crates/rune/src/lib.rs",
            "crates/rune/src/old_wsl.rs",
        ]
        .map(PathBuf::from)
        .to_vec()
    }

    #[test]
    fn a_shortened_path_names_the_one_file_that_ends_with_it() {
        let found = |path: &str| ending_with(&files(), Path::new(path), FILE);
        assert_eq!(
            found("host/src/wsl.rs"),
            Found::One("crates/host/src/wsl.rs".into())
        );
        assert_eq!(found("wsl.rs"), Found::One("crates/host/src/wsl.rs".into()));
        assert_eq!(found("src/lib.rs"), Found::Several);
        assert_eq!(found("src/gone.rs"), Found::Nothing);
    }

    #[test]
    fn a_shortened_folder_counts_once_however_many_files_it_holds() {
        let found = |path: &str| ending_with(&files(), Path::new(path), Target::Folder);
        assert_eq!(found("host/src"), Found::One("crates/host/src".into()));
        assert_eq!(found("src"), Found::Several);
    }
}
