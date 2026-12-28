use super::Host;
use krad_domain::TerminalId;
use krad_extensions::api::manifest::{MenuContribution, MenuTarget};
use krad_extensions::api::protocol::CommandTarget;
use krad_extensions::api::{Icon, QualifiedCommand};
use std::path::{Path, PathBuf};

const WILDCARD: char = '*';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuPlace {
    File(PathBuf),
    Folder(PathBuf),
    Tab { title: String, terminal: TerminalId },
    Group { name: String, root: PathBuf },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuEntry {
    pub(crate) title: String,
    pub(crate) icon: Option<Icon>,
    pub(crate) command: QualifiedCommand,
    pub(crate) target: CommandTarget,
}

fn matches_name(pattern: &str, name: &str) -> bool {
    match pattern.split_once(WILDCARD) {
        Some((start, end)) => {
            name.len() > start.len() + end.len() && name.starts_with(start) && name.ends_with(end)
        }
        None => pattern == name,
    }
}

fn is_offered(menu: &MenuContribution, place: &MenuPlace) -> bool {
    let is_file = |path: &Path| {
        let name = path.file_name().and_then(|name| name.to_str());
        let mut patterns = menu.files.iter();
        menu.files.is_empty()
            || name.is_some_and(|name| patterns.any(|pattern| matches_name(pattern, name)))
    };
    match (menu.target, place) {
        (MenuTarget::File, MenuPlace::File(path)) => is_file(path),
        (MenuTarget::Folder, MenuPlace::Folder(_))
        | (MenuTarget::Tab, MenuPlace::Tab { .. })
        | (MenuTarget::Group, MenuPlace::Group { .. }) => true,
        _ => false,
    }
}

impl Host {
    pub(crate) fn menu(&self, place: &MenuPlace) -> Vec<MenuEntry> {
        let entries = self.manifests().flat_map(|manifest| {
            let menus = manifest.contributes.menus.iter();
            menus
                .filter(|menu| is_offered(menu, place))
                .filter_map(|menu| {
                    let mut commands = manifest.contributes.commands.iter();
                    let command = commands.find(|command| command.id == menu.command)?;
                    let target = match place.clone() {
                        MenuPlace::File(path) => CommandTarget::File { path },
                        MenuPlace::Folder(path) => CommandTarget::Folder { path },
                        MenuPlace::Group { name, root } => CommandTarget::Group { name, root },
                        MenuPlace::Tab { title, terminal } => CommandTarget::Tab {
                            title,
                            terminal: self.terminals.handle_of(&manifest.id, terminal),
                        },
                    };
                    Some(MenuEntry {
                        title: command.title.clone(),
                        icon: command.icon,
                        command: QualifiedCommand {
                            extension: manifest.id.clone(),
                            command: command.id.clone(),
                        },
                        target,
                    })
                })
        });
        entries.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::matches_name;

    #[test]
    fn a_file_pattern_takes_one_wildcard_anywhere() {
        for (pattern, name) in [
            ("Dockerfile", "Dockerfile"),
            ("*.Dockerfile", "web.Dockerfile"),
            ("Dockerfile.*", "Dockerfile.web"),
            ("compose.*.yml", "compose.dev.yml"),
        ] {
            assert!(matches_name(pattern, name), "{pattern} takes {name}");
        }
        for (pattern, name) in [
            ("Dockerfile", "Dockerfile.web"),
            ("*.Dockerfile", ".Dockerfile"),
            ("Dockerfile.*", "Dockerfile"),
        ] {
            assert!(!matches_name(pattern, name), "{pattern} leaves {name}");
        }
    }
}
