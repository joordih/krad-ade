use super::status;
use krad_domain::FilePatch;
use krad_store::{FileArrangement, FileSort, FileView};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

const LONGEST_NUMBER: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum ListRow {
    Folder {
        path: PathBuf,
        name: String,
        depth: u8,
        files: usize,
        is_open: bool,
    },
    File {
        index: usize,
        depth: u8,
    },
}

#[derive(Default)]
struct Folder {
    folders: BTreeMap<(String, String), Folder>,
    files: Vec<usize>,
}

fn text(name: &std::ffi::OsStr) -> String {
    name.to_string_lossy().into_owned()
}

fn natural(name: &str) -> String {
    let mut key = String::with_capacity(name.len());
    let mut digits = String::new();
    let add = |key: &mut String, digits: &mut String| {
        if !digits.is_empty() {
            let zeros = LONGEST_NUMBER.saturating_sub(digits.len());
            key.extend(std::iter::repeat_n('0', zeros));
            key.push_str(digits);
            digits.clear();
        }
    };
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            add(&mut key, &mut digits);
            key.push(ch);
        }
    }
    add(&mut key, &mut digits);
    key
}

fn file_name(path: &Path) -> String {
    natural(&text(path.file_name().unwrap_or(path.as_os_str())))
}

fn kind(path: &Path) -> String {
    path.extension()
        .map_or_else(String::new, |ending| text(ending).to_lowercase())
}

fn compare(a: &FilePatch, b: &FilePatch, sort: FileSort, names: impl Fn() -> Ordering) -> Ordering {
    match sort {
        FileSort::Name => names(),
        FileSort::NameReversed => names().reverse(),
        FileSort::Status => status(a).0.cmp(status(b).0).then_with(names),
        FileSort::Kind => kind(&a.path).cmp(&kind(&b.path)).then_with(names),
    }
}

impl Folder {
    fn insert(&mut self, path: &Path, index: usize) {
        let mut folder = self;
        for part in path.parent().into_iter().flat_map(Path::iter) {
            let name = text(part);
            folder = folder.folders.entry((natural(&name), name)).or_default();
        }
        folder.files.push(index);
    }

    fn count(&self) -> usize {
        self.files.len() + self.folders.values().map(Self::count).sum::<usize>()
    }

    fn only_folder(&self) -> Option<(&str, &Self)> {
        if !self.files.is_empty() || self.folders.len() != 1 {
            return None;
        }
        let ((_, name), folder) = self.folders.first_key_value()?;
        Some((name, folder))
    }
}

struct Listing<'a> {
    folded: &'a HashSet<PathBuf>,
    is_reversed: bool,
    rows: Vec<ListRow>,
}

impl Listing<'_> {
    fn add(&mut self, folder: &Folder, base: &Path, depth: u8) {
        let mut folders: Vec<_> = folder.folders.iter().collect();
        if self.is_reversed {
            folders.reverse();
        }
        for ((_, name), mut inner) in folders {
            let mut path = base.join(name);
            let mut name = name.clone();
            while let Some((next, folder)) = inner.only_folder() {
                path.push(next);
                name = format!("{name}/{next}");
                inner = folder;
            }
            let is_open = !self.folded.contains(&path);
            self.rows.push(ListRow::Folder {
                path: path.clone(),
                name,
                depth,
                files: inner.count(),
                is_open,
            });
            if is_open {
                self.add(inner, &path, depth.saturating_add(1));
            }
        }
        let files = folder.files.iter();
        self.rows
            .extend(files.map(|&index| ListRow::File { index, depth }));
    }
}

pub(super) fn list_rows(
    patches: &[FilePatch],
    arrangement: FileArrangement,
    folded: &HashSet<PathBuf>,
) -> Vec<ListRow> {
    let mut order: Vec<usize> = (0..patches.len()).collect();
    let keys: Vec<String> = patches.iter().map(|file| file_name(&file.path)).collect();
    order.sort_by(|&a, &b| {
        let named = || {
            let names = keys[a].cmp(&keys[b]);
            names.then_with(|| patches[a].path.cmp(&patches[b].path))
        };
        compare(&patches[a], &patches[b], arrangement.sort, named)
    });
    if arrangement.view == FileView::List {
        return order
            .into_iter()
            .map(|index| ListRow::File { index, depth: 0 })
            .collect();
    }
    let mut root = Folder::default();
    for index in order {
        root.insert(&patches[index].path, index);
    }
    let mut listing = Listing {
        folded,
        is_reversed: arrangement.sort == FileSort::NameReversed,
        rows: Vec::with_capacity(patches.len()),
    };
    listing.add(&root, Path::new(""), 0);
    listing.rows
}

pub(super) fn folders(patches: &[FilePatch]) -> HashSet<PathBuf> {
    list_rows(patches, FileArrangement::default(), &HashSet::new())
        .into_iter()
        .filter_map(|row| match row {
            ListRow::Folder { path, .. } => Some(path),
            ListRow::File { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{parse_patch, PatchStatus};

    fn patches(paths: &[&str]) -> Vec<FilePatch> {
        let patches = paths.iter().map(|path| {
            format!("diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+x\n")
        });
        parse_patch(&patches.collect::<Vec<_>>().concat())
    }

    fn shape(files: &[FilePatch], arrangement: FileArrangement, folded: &[&str]) -> Vec<String> {
        let folded = folded.iter().map(PathBuf::from).collect();
        list_rows(files, arrangement, &folded)
            .into_iter()
            .map(|row| match row {
                ListRow::Folder {
                    name,
                    depth,
                    files,
                    is_open,
                    ..
                } => format!("{depth} {name} {files} {is_open}"),
                ListRow::File { index, depth } => {
                    format!("{depth} {}", files[index].path.display())
                }
            })
            .collect()
    }

    #[test]
    fn folders_nest_join_when_alone_and_hide_their_files_when_folded() {
        let files = patches(&[
            "runtime/src/bus.rs",
            "runtime/src/bus/queue.rs",
            "README.md",
            "krad-ui/src/list.rs",
        ]);
        let tree = FileArrangement::default();
        assert_eq!(
            shape(&files, tree, &[]),
            [
                "0 krad-ui/src 1 true",
                "1 krad-ui/src/list.rs",
                "0 runtime/src 2 true",
                "1 bus 1 true",
                "2 runtime/src/bus/queue.rs",
                "1 runtime/src/bus.rs",
                "0 README.md",
            ]
        );
        assert_eq!(
            shape(&files, tree, &["runtime/src"]),
            [
                "0 krad-ui/src 1 true",
                "1 krad-ui/src/list.rs",
                "0 runtime/src 2 false",
                "0 README.md",
            ]
        );
        assert_eq!(folders(&files).len(), 3);
    }

    #[test]
    fn numbers_in_names_count_as_numbers() {
        let files = patches(&["file10.rs", "file2.rs", "File1.rs"]);
        assert_eq!(
            shape(&files, FileArrangement::default(), &[]),
            ["0 File1.rs", "0 file2.rs", "0 file10.rs"]
        );
    }

    #[test]
    fn a_flat_list_follows_the_chosen_order() {
        let mut files = patches(&["src/b.rs", "docs/c.md", "a.toml"]);
        files[0].status = PatchStatus::Modified;
        let sorted = |sort| {
            let view = FileView::List;
            shape(&files, FileArrangement { view, sort }, &[])
        };
        assert_eq!(
            sorted(FileSort::Name),
            ["0 a.toml", "0 src/b.rs", "0 docs/c.md"]
        );
        assert_eq!(
            sorted(FileSort::NameReversed),
            ["0 docs/c.md", "0 src/b.rs", "0 a.toml"]
        );
        assert_eq!(
            sorted(FileSort::Status),
            ["0 a.toml", "0 docs/c.md", "0 src/b.rs"]
        );
        assert_eq!(
            sorted(FileSort::Kind),
            ["0 docs/c.md", "0 src/b.rs", "0 a.toml"]
        );
    }
}
