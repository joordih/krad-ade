use super::{tree, Kind, Model};
use crate::ui::Load;
use rune::Tx;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Reveal {
    pub(super) folders: Vec<PathBuf>,
    pub(super) target: Option<PathBuf>,
}

impl Model {
    pub(super) fn reveal(&mut self, path: &Path, folder: bool) {
        let mut folders: Vec<PathBuf> = path
            .ancestors()
            .skip(usize::from(!folder))
            .filter(|ancestor| !ancestor.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        folders.reverse();
        self.reveal = Reveal {
            folders,
            target: Some(path.to_path_buf()),
        };
    }

    fn node_of(&self, path: &Path) -> Option<usize> {
        self.tree.iter().position(|node| node.path == path)
    }

    pub(super) fn advance_reveal(&mut self, tx: &mut Tx) -> bool {
        if matches!(self.listing, Load::Pending(_)) {
            return false;
        }
        while let Some(folder) = self.reveal.folders.first() {
            let Some(index) = self.node_of(folder) else {
                self.reveal = Reveal::default();
                return false;
            };
            self.reveal.folders.remove(0);
            if self.tree[index].kind == Kind::Closed {
                self.expand(Some(index));
                return true;
            }
        }
        let Some(target) = self.reveal.target.take() else {
            return false;
        };
        let Some(index) = self.node_of(&target) else {
            return false;
        };
        tx.scroll_into_view(tree::row_key(index));
        true
    }
}
