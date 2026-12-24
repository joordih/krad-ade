use super::{references::reference, Model};
use crate::features::chat::viewer::{Photo, Source};
use krad_domain::ImageFormat;
use std::path::{Component, Path, PathBuf};

const FENCES: [&str; 2] = ["```", "~~~"];
const EMPHASIS: char = '*';
const AFTER: [char; 7] = [EMPHASIS, '.', ',', ';', ':', '!', '?'];
const CODE: char = '`';
const MOST: usize = 8;

fn resolve(folder: &Path, target: &str) -> Option<PathBuf> {
    let path = Path::new(target);
    ImageFormat::try_from(path).ok()?;
    if path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    if path.is_absolute() {
        return Some(path.to_owned());
    }
    path.components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        .then(|| folder.join(path.strip_prefix(".").unwrap_or(path)))
}

fn is_whole_path(code: &str) -> bool {
    Path::new(code).is_absolute() && ImageFormat::try_from(Path::new(code)).is_ok()
}

pub(super) fn spaced_path(code: &str) -> bool {
    code.contains(char::is_whitespace) && is_whole_path(code)
}

fn plain(word: &str) -> &str {
    word.trim_start_matches(EMPHASIS).trim_end_matches(AFTER)
}

fn targets(line: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for (at, piece) in line.split(CODE).enumerate() {
        if at % 2 == 1 && is_whole_path(piece) {
            found.push(piece);
        } else {
            found.extend(
                piece
                    .split_whitespace()
                    .filter_map(|word| reference(plain(word))),
            );
        }
    }
    found
}

fn paths(folder: &Path, text: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut is_fenced = false;
    for line in text.lines() {
        if FENCES
            .iter()
            .any(|fence| line.trim_start().starts_with(fence))
        {
            is_fenced = !is_fenced;
        } else if !is_fenced {
            for path in targets(line)
                .into_iter()
                .filter_map(|target| resolve(folder, target))
            {
                if !found.contains(&path) {
                    found.push(path);
                }
            }
        }
    }
    found.truncate(MOST);
    found
}

fn photo(path: PathBuf) -> Photo {
    Photo {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        source: Source::File(path),
    }
}

impl Model {
    pub(super) fn picture(&self, target: &str) -> Option<Photo> {
        resolve(self.folder.as_deref()?, target).map(photo)
    }

    pub(super) fn mentioned(&self, text: &str) -> Vec<PathBuf> {
        self.folder
            .as_deref()
            .map_or_else(Vec::new, |folder| paths(folder, text))
    }
}

pub(super) fn photos(paths: Vec<PathBuf>) -> impl Iterator<Item = Photo> {
    paths.into_iter().map(photo)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        paths(Path::new("/work"), text)
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn an_answer_names_its_pictures_in_order_and_once() {
        let answer = "Done: `/tmp/cap 1.png` and **/tmp/b.jpeg**.\n\
             ![Chart](out/chart.png), again `/tmp/cap 1.png`\n\
             - ./c.webp and `src/main.rs`";
        assert_eq!(
            found(answer),
            [
                "/tmp/cap 1.png",
                "/tmp/b.jpeg",
                "/work/out/chart.png",
                "/work/c.webp"
            ]
        );
    }

    #[test]
    fn code_blocks_web_pictures_and_other_folders_are_left_alone() {
        let answer = "```\n/tmp/a.png\n```\nhttps://example.com/b.png ../c.png `../d.png`";
        assert_eq!(found(answer), Vec::<String>::new());
    }

    #[test]
    fn a_chat_elsewhere_shows_no_pictures_of_this_computer() {
        let model = Model::default();
        assert!(model.picture("/tmp/a.png").is_none());
        assert_eq!(model.mentioned("/tmp/a.png"), Vec::<PathBuf>::new());
    }
}
