use super::{Browser, Kind, Node, Source};
use crate::{features::editor::highlight_lines, runtime::bridge::files::Project};
use krad_domain::PatchStatus;
use krad_host::HostLink;
use std::path::PathBuf;

const FOLDER: &str = "src";
const FILE: &str = "src/session.rs";
const TEXT: &str = r"use std::time::Duration;

const RETRY: Duration = Duration::from_secs(2);

pub struct Session {
    pub title: String,
    pub is_open: bool,
}

impl Session {
    pub fn close(&mut self) {
        self.is_open = false;
    }
}
";

fn nodes(kind: Kind, paths: &[&str]) -> impl Iterator<Item = Node> {
    paths
        .iter()
        .map(move |path| Node {
            path: path.into(),
            kind,
            depth: u16::from(path.contains('/')),
        })
        .collect::<Vec<_>>()
        .into_iter()
}

impl Browser {
    pub(crate) fn sample(scope: (Project, HostLink)) -> Self {
        let mut browser = Self {
            scope: Some(scope),
            selected: Some(FILE.into()),
            source: Some(Source {
                path: FILE.into(),
                lines: highlight_lines(FILE.as_ref(), TEXT),
            }),
            statuses: [(FILE.into(), PatchStatus::Modified)].into(),
            open: [FOLDER.into()].into(),
            ..Self::default()
        };
        browser.folders.insert(
            PathBuf::new(),
            nodes(Kind::Closed, &["docs", FOLDER, "tests"])
                .chain(nodes(Kind::File, &["Cargo.toml", "README.md"]))
                .collect(),
        );
        browser.folders.insert(
            FOLDER.into(),
            nodes(Kind::File, &["src/lib.rs", "src/main.rs", FILE]).collect(),
        );
        browser.arrange();
        browser
    }
}
