mod lookup;

use super::{
    note_links, note_tags, title_from_stem, LinkSyntax, Note, NoteLink, KEY_ALIASES, KEY_TAGS,
    NOTE_EXTENSION,
};

const PATH_SEPARATOR: char = '/';
const CURRENT_DIR: &str = ".";
const PARENT_DIR: &str = "..";
const EXTENSION_DOT: char = '.';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultNote {
    pub path: String,
    pub title: String,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    pub links: Vec<(NoteLink, String)>,
    pub body: String,
    pub generated: bool,
    pub edited: bool,
}

impl VaultNote {
    fn index(path: String, note: Note) -> Self {
        let body_lines: Vec<&str> = note.body.lines().collect();
        let links = note_links(&note.body)
            .into_iter()
            .map(|link| {
                let text = body_lines
                    .get(link.line)
                    .map_or_default(|line| line.trim().to_owned());
                (link, text)
            })
            .collect();
        let mut tags = note.properties.list(KEY_TAGS);
        for tag in note_tags(&note.body) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        let stem = path
            .rsplit(PATH_SEPARATOR)
            .next()
            .unwrap_or(&path)
            .trim_end_matches(&format!("{EXTENSION_DOT}{NOTE_EXTENSION}"))
            .to_owned();
        VaultNote {
            generated: note.is_generated(),
            edited: note.is_edited(),

            title: note.title(&title_from_stem(&stem)),
            aliases: note.properties.list(KEY_ALIASES),
            tags,
            links,
            path,
            body: note.body,
        }
    }

    #[must_use]
    pub fn stem(&self) -> &str {
        let name = self
            .path
            .rsplit(PATH_SEPARATOR)
            .next()
            .unwrap_or(&self.path);
        name.strip_suffix(&format!("{EXTENSION_DOT}{NOTE_EXTENSION}"))
            .unwrap_or(name)
    }

    #[must_use]
    pub fn folder(&self) -> &str {
        self.path
            .rsplit_once(PATH_SEPARATOR)
            .map_or("", |(folder, _)| folder)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backlink {
    pub from: String,
    pub line: usize,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultIndex {
    notes: Vec<VaultNote>,
    lookup: lookup::Lookup,
}

fn normalise(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(PATH_SEPARATOR) {
        match part {
            "" | CURRENT_DIR => {}
            PARENT_DIR => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join(&PATH_SEPARATOR.to_string()))
}

fn has_extension(path: &str) -> bool {
    path.rsplit(PATH_SEPARATOR)
        .next()
        .is_some_and(|name| name.contains(EXTENSION_DOT))
}

impl VaultIndex {
    #[must_use]
    pub fn new(notes: impl IntoIterator<Item = (String, Note)>) -> Self {
        let mut notes: Vec<VaultNote> = notes
            .into_iter()
            .map(|(path, note)| VaultNote::index(path, note))
            .collect();
        notes.sort_by_key(|note| note.path.to_lowercase());
        let lookup = lookup::Lookup::new(&notes);
        Self { notes, lookup }
    }

    pub fn replace(&mut self, path: &str, note: Note) -> Option<VaultNote> {
        let index = self.position(path)?;
        let updated = VaultNote::index(path.to_owned(), note);
        let old = std::mem::replace(&mut self.notes[index], updated);
        self.lookup
            .replace_aliases(index, &old.aliases, &self.notes[index].aliases);
        Some(old)
    }

    #[must_use]
    pub fn notes(&self) -> &[VaultNote] {
        &self.notes
    }

    #[must_use]
    pub fn note(&self, path: &str) -> Option<&VaultNote> {
        self.position(path).map(|i| &self.notes[i])
    }

    #[must_use]
    pub fn position(&self, path: &str) -> Option<usize> {
        self.lookup.position(path)
    }

    #[must_use]
    pub fn resolve(&self, from: &str, link: &NoteLink) -> Option<&str> {
        if link.is_external() {
            return None;
        }
        if link.target.is_empty() {
            return self.note(from).map(|note| note.path.as_str());
        }
        let from_folder = self.note(from).map_or("", VaultNote::folder);
        match link.syntax {
            LinkSyntax::Markdown => {
                let joined = if from_folder.is_empty() {
                    link.target.clone()
                } else {
                    format!("{from_folder}{PATH_SEPARATOR}{}", link.target)
                };
                let path = normalise(&joined)?;
                let path = if has_extension(&path) {
                    path
                } else {
                    format!("{path}{EXTENSION_DOT}{NOTE_EXTENSION}")
                };
                self.note(&path).map(|note| note.path.as_str())
            }
            LinkSyntax::Wiki => self.resolve_name(from_folder, &link.target),
        }
    }

    fn resolve_name(&self, from_folder: &str, name: &str) -> Option<&str> {
        let name = name
            .trim()
            .trim_end_matches(&format!("{EXTENSION_DOT}{NOTE_EXTENSION}"));
        if name.contains(PATH_SEPARATOR) {
            let wanted = format!("{}{EXTENSION_DOT}{NOTE_EXTENSION}", normalise(name)?);
            return self.lookup.suffix(&self.notes, &wanted);
        }
        self.lookup.named(&self.notes, from_folder, name)
    }

    #[must_use]
    pub fn backlinks(&self, path: &str) -> Vec<Backlink> {
        self.notes
            .iter()
            .filter(|note| note.path != path)
            .flat_map(|note| {
                note.links
                    .iter()
                    .filter(|(link, _)| self.resolve(&note.path, link) == Some(path))
                    .map(|(link, text)| Backlink {
                        from: note.path.clone(),
                        line: link.line,
                        text: text.clone(),
                    })
            })
            .collect()
    }

    #[must_use]
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for tag in self.notes.iter().flat_map(|note| &note.tags) {
            match counts
                .iter_mut()
                .find(|(known, _)| known.eq_ignore_ascii_case(tag))
            {
                Some((_, count)) => *count += 1,
                None => counts.push((tag.clone(), 1)),
            }
        }
        counts.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        counts
    }

    #[must_use]
    pub fn has_tag(&self, path: &str, tag: &str) -> bool {
        self.note(path).is_some_and(|note| {
            note.tags.iter().any(|own| {
                own.eq_ignore_ascii_case(tag)
                    || own
                        .to_lowercase()
                        .starts_with(&format!("{}{PATH_SEPARATOR}", tag.to_lowercase()))
            })
        })
    }

    #[must_use]
    pub fn find(&self, query: &str, limit: usize) -> Vec<&VaultNote> {
        let query = query.trim().to_lowercase();
        let mut found: Vec<(bool, usize, &VaultNote)> = self
            .notes
            .iter()
            .filter_map(|note| {
                let names = std::iter::once(note.title.as_str())
                    .chain(std::iter::once(note.stem()))
                    .chain(note.aliases.iter().map(String::as_str))
                    .map(str::to_lowercase);
                let mut best: Option<(bool, usize)> = None;
                for name in names {
                    if name.contains(&query) {
                        let rank = (!name.starts_with(&query), name.len());
                        best = Some(best.map_or(rank, |known: (bool, usize)| known.min(rank)));
                    }
                }
                best.map(|(starts, length)| (starts, length, note))
            })
            .collect();
        found.sort_by_key(|(starts, length, note)| (*starts, *length, note.path.clone()));
        found
            .into_iter()
            .take(limit)
            .map(|(_, _, note)| note)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> VaultIndex {
        let note = |text: &str| Note::parse(text);
        VaultIndex::new([
            ("Plan.md".to_owned(), note("# Plan\n\nSee [[Architecture]] and [[Ideas]].\n#project\n")),
            ("Docs/Architecture.md".to_owned(), note("---\naliases: [Arch]\ntags: [design]\n---\n# Architecture\nBack to [the plan](../Plan.md).\n")),
            ("Ideas.md".to_owned(), note("[[Arch]] and [[Docs/Architecture#Crates]] #project/krad\n")),
            ("Archive/Ideas.md".to_owned(), note("Old ideas.\n")),
        ])
    }

    #[test]
    fn replacing_one_note_matches_reindexing_without_copying_other_bodies() {
        let build = |text: &str| {
            VaultIndex::new([
                (
                    "a.md".into(),
                    Note::parse("---\naliases: [Shared]\n---\n[[Old]]"),
                ),
                ("b.md".into(), Note::parse(text)),
                (
                    "c.md".into(),
                    Note::parse("---\naliases: [Shared]\n---\n[[New]]"),
                ),
            ])
        };
        let mut index = build("---\naliases: [Old, Shared]\n---\n# Before");
        let body = index.notes()[0].body.as_ptr();
        for text in [
            "---\naliases: [New, shared]\n---\n# After\n[[a]] #tag",
            "# No aliases",
            "---\naliases: [Shared]\n---\n# Back",
        ] {
            assert!(index.replace("b.md", Note::parse(text)).is_some());
            assert_eq!(index, build(text));
            assert_eq!(index.notes()[0].body.as_ptr(), body);
        }
        let before = index.clone();
        assert!(index.replace("missing.md", Note::parse("")).is_none());
        assert_eq!(index, before);
    }

    fn link(target: &str, syntax: LinkSyntax) -> NoteLink {
        NoteLink {
            target: target.to_owned(),
            heading: None,
            alias: None,
            embed: false,
            syntax,
            line: 0,
        }
    }

    #[test]
    fn links_resolve_by_stem_alias_path_and_relative_path() {
        let index = vault();
        assert_eq!(
            index.resolve("Plan.md", &link("Architecture", LinkSyntax::Wiki)),
            Some("Docs/Architecture.md")
        );
        assert_eq!(
            index.resolve("Plan.md", &link("arch", LinkSyntax::Wiki)),
            Some("Docs/Architecture.md")
        );
        assert_eq!(
            index.resolve("Plan.md", &link("Docs/Architecture", LinkSyntax::Wiki)),
            Some("Docs/Architecture.md")
        );
        assert_eq!(
            index.resolve(
                "Docs/Architecture.md",
                &link("../Plan.md", LinkSyntax::Markdown)
            ),
            Some("Plan.md")
        );
        assert_eq!(
            index.resolve("Plan.md", &link("../../outside.md", LinkSyntax::Markdown)),
            None
        );
        assert_eq!(
            index.resolve("Plan.md", &link("Missing", LinkSyntax::Wiki)),
            None
        );
        assert_eq!(
            index.resolve("Plan.md", &link("https://x.dev", LinkSyntax::Markdown)),
            None
        );
    }

    #[test]
    fn an_ambiguous_name_prefers_the_linking_folder_then_the_shallowest() {
        let index = vault();
        assert_eq!(
            index.resolve("Plan.md", &link("Ideas", LinkSyntax::Wiki)),
            Some("Ideas.md")
        );
        assert_eq!(
            index.resolve("Archive/Ideas.md", &link("Ideas", LinkSyntax::Wiki)),
            Some("Archive/Ideas.md")
        );
    }

    #[test]
    fn exact_paths_and_wiki_names_keep_distinct_matching_rules() {
        let index = VaultIndex::new([
            (
                "Other/Start.md".into(),
                Note::parse("---\naliases: [Guide, Entry]\n---\n# Start"),
            ),
            ("Other/Here.md".into(), Note::parse("# Here")),
            ("Folder/Guide.md".into(), Note::parse("# Guide")),
            ("Archive/Folder/Guide.md".into(), Note::parse("# Older")),
            (
                "EntryPoint.md".into(),
                Note::parse("---\naliases: [Entry]\n---\n# Entry point"),
            ),
        ]);
        let from = "Other/Here.md";
        let wiki = |name| index.resolve(from, &link(name, LinkSyntax::Wiki));
        assert_eq!(wiki("GUIDE"), Some("Folder/Guide.md"));
        assert_eq!(wiki("entry"), Some("Other/Start.md"));
        assert_eq!(wiki("folder/GUIDE"), Some("Archive/Folder/Guide.md"));
        assert_eq!(
            index.resolve(from, &link("../Folder/Guide", LinkSyntax::Markdown)),
            Some("Folder/Guide.md")
        );
        assert_eq!(
            index.resolve(from, &link("../folder/guide", LinkSyntax::Markdown)),
            None
        );
        for (i, note) in index.notes().iter().enumerate() {
            assert_eq!(index.position(&note.path), Some(i));
        }
    }

    #[test]
    fn backlinks_list_each_linking_line() {
        let index = vault();
        let back = index.backlinks("Docs/Architecture.md");
        let from: Vec<&str> = back.iter().map(|link| link.from.as_str()).collect();
        assert_eq!(from, ["Ideas.md", "Ideas.md", "Plan.md"]);
        assert_eq!(back[2].text, "See [[Architecture]] and [[Ideas]].");
    }

    #[test]
    fn tags_come_from_the_body_and_the_properties_and_nest() {
        let index = vault();
        assert_eq!(
            index.tags(),
            [
                ("design".to_owned(), 1),
                ("project".to_owned(), 1),
                ("project/krad".to_owned(), 1)
            ]
        );
        assert!(index.has_tag("Ideas.md", "project"));
        assert!(!index.has_tag("Archive/Ideas.md", "project"));
    }

    #[test]
    fn finding_matches_titles_stems_and_aliases() {
        let index = vault();
        let paths: Vec<&str> = index
            .find("arch", 10)
            .iter()
            .map(|note| note.path.as_str())
            .collect();
        assert_eq!(paths, ["Docs/Architecture.md"]);
        let ideas: Vec<&str> = index
            .find("idea", 10)
            .iter()
            .map(|note| note.path.as_str())
            .collect();
        assert_eq!(ideas, ["Archive/Ideas.md", "Ideas.md"]);
    }
}
