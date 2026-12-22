use super::{files, Kind, ListingResult, Model, Node};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub(crate) const RELOAD: &str = "Reload workspace";

#[derive(Default, PartialEq, Eq)]
pub(super) enum Reload {
    #[default]
    Idle,
    Requested,
    Tree,
}

fn refreshed_tree(
    link: &krad_host::HostLink,
    root: &Path,
    expanded: &HashSet<PathBuf>,
) -> Result<Vec<Node>, String> {
    let roots = files::list_on(link, root, Path::new(""), 0)?;
    let mut stack: Vec<_> = roots.into_iter().rev().collect();
    let mut rows = Vec::new();
    while let Some(mut node) = stack.pop() {
        if node.kind == Kind::Closed && expanded.contains(&node.path) {
            let children = files::list_on(link, root, &node.path, node.depth.saturating_add(1))
                .map_err(|error| format!("{}: {error}", node.path.display()))?;
            stack.extend(children.into_iter().rev());
            node.kind = Kind::Open;
        }
        rows.push(node);
    }
    Ok(rows)
}

impl Model {
    pub(crate) fn request_reload(&mut self, root: &Path) {
        if self.root == root {
            self.reload = Reload::Requested;
        }
    }

    pub(super) fn reload_visible(&mut self) {
        if self.reload == Reload::Requested {
            self.reload = Reload::Tree;
            self.refresh_search();
            if let Some(path) = self.selected_path().map(Path::to_owned) {
                self.load_source(path);
            }
        }
        if self.search.is_some() || self.reload != Reload::Tree {
            return;
        }
        self.reload = Reload::Idle;
        let root = self.root.clone();
        let expanded: HashSet<_> = self
            .tree
            .iter()
            .enumerate()
            .filter(|(index, node)| node.kind == Kind::Open || Some(*index) == self.expanding)
            .map(|(_, node)| node.path.clone())
            .collect();
        self.expanding = None;
        let diagnosed: HashSet<_> = self
            .problems
            .iter()
            .filter_map(|p| p.path.clone())
            .collect();
        let link = self.link();
        self.listing.start(move || {
            let nodes = refreshed_tree(&link, &root, &expanded)?;
            let missing = diagnosed
                .into_iter()
                .filter(|path| link.is_local() && files::missing(&root, path))
                .collect();
            Ok(ListingResult {
                nodes,
                branch: link
                    .is_local()
                    .then(|| files::read_git_head(&root))
                    .flatten(),
                missing,
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::editor::{
            tests::{runtime, settle},
            Problem,
        },
        features::palette::TestProject,
        ui::Load,
        State,
    };
    use std::{error::Error, fs};

    #[test]
    fn reloading_preserves_expanded_paths_and_refreshes_only_visible_content(
    ) -> Result<(), Box<dyn Error>> {
        let dir = TestProject::new(
            "reload-tree",
            &[
                "lib/sub/selected.txt",
                "lib/removed.txt",
                "other/unseen.txt",
            ],
        )?;
        let root = &dir.0;
        let mut rt = runtime(State::default());
        let selected = Path::new("lib/sub/selected.txt");
        rt.update(|s, _| {
            s.home
                .editor
                .open_project_file(root, selected.to_owned(), &s.home.drafts);
        });
        settle(&mut rt, root)?;
        fs::remove_file(root.join("lib/removed.txt"))?;
        fs::write(root.join("lib/sub/new.txt"), "new")?;
        fs::write(root.join(selected), "changed")?;
        fs::create_dir(root.join("a"))?;
        rt.update(|s, tx| {
            let editor = &mut s.home.editor;
            for file in ["lib/removed.txt", "lib/sub/selected.txt"] {
                editor.problems.push(Problem {
                    path: Some(file.into()),
                    message: "problem".into(),
                    severity: krad_domain::ProblemSeverity::Error,
                    line: Some(1),
                });
            }
            editor.find_in_files(tx);
            editor.request_reload(root);
        });
        settle(&mut rt, root)?;
        let editor = &rt.state.home.editor;
        assert!(editor.reload == Reload::Tree);
        assert!(editor
            .tree
            .iter()
            .any(|n| n.path == Path::new("lib/removed.txt")));
        assert!(matches!(&editor.source, Load::Ready(lines) if lines[0].text=="changed"));
        rt.update(|s, _| s.home.editor.close_search());
        settle(&mut rt, root)?;
        let editor = &rt.state.home.editor;
        let paths: Vec<_> = editor.tree.iter().map(|n| n.path.as_path()).collect();
        assert_eq!(
            paths,
            [
                "a",
                "lib",
                "lib/sub",
                "lib/sub/new.txt",
                "lib/sub/selected.txt",
                "other"
            ]
            .map(Path::new)
        );
        assert!(editor.tree[1].kind == Kind::Open && editor.tree[2].kind == Kind::Open);
        assert_eq!(editor.selected_path(), Some(selected));
        assert_eq!(editor.problems.len(), 1);
        assert_eq!(editor.problems[0].path.as_deref(), Some(selected));
        Ok(())
    }
}
