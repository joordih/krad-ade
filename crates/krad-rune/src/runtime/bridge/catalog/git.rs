use krad_domain::{EnvironmentData, GroupGit, Host};
use krad_protocol::GitRead;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

type Key = (Host, PathBuf);

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::runtime::bridge) struct Reads(HashMap<Key, Arc<GroupGit>>);

fn is_open(environments: &[EnvironmentData], host: &Host, root: &Path) -> bool {
    environments
        .iter()
        .any(|env| &env.host == host && env.groups.iter().any(|group| group.root == root))
}

impl Reads {
    pub(super) fn replace(&mut self, reads: Vec<GitRead>, environments: &[EnvironmentData]) {
        self.0.clear();
        for read in reads {
            self.apply(read, environments);
        }
    }

    pub(super) fn apply(&mut self, read: GitRead, environments: &[EnvironmentData]) {
        if !is_open(environments, &read.host, &read.root) {
            return;
        }
        let key = (read.host, read.root);
        match read.git {
            Some(git) => {
                self.0.insert(key, Arc::from(git));
            }
            None => {
                self.0.remove(&key);
            }
        }
    }

    pub(super) fn retain_open(&mut self, environments: &[EnvironmentData]) {
        self.0
            .retain(|(host, root), _| is_open(environments, host, root));
    }

    pub(super) fn at(&self, host: &Host, root: &Path) -> Option<&Arc<GroupGit>> {
        self.0
            .iter()
            .find(|((kept, path), _)| kept == host && path == root)
            .map(|(_, git)| git)
    }
}
