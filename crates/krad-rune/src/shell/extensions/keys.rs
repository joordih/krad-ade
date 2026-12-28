use crate::runtime::extensions::Host;
use crate::shell::Model;
use krad_domain::ExtensionId;
use krad_extensions::api::manifest::KeybindingContribution;
use krad_extensions::api::QualifiedCommand;
use rune::{Chord, ChordKey, ChordMod, KeyEvent, KeyPlatform, Tx};

const SEPARATOR: char = '-';
const CHORD_SEPARATOR: &str = "+";
const MINUS: &str = "minus";
const PRIMARY_NAME: &str = "secondary";
const PRIMARY: &str = "mod";
const UNREADABLE: &str = "Krad cannot read this shortcut, or it has no modifier key.";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Conflict {
    Unreadable,
    Taken(ExtensionId),
}

struct Planned<'a> {
    command: QualifiedCommand,
    keys: &'a str,
    chord: Result<Chord, Conflict>,
}

fn platform_keys(binding: &KeybindingContribution, platform: KeyPlatform) -> Option<&str> {
    match platform {
        KeyPlatform::Mac => binding.macos.as_deref(),
        KeyPlatform::Windows => binding.windows.as_deref(),
        KeyPlatform::Linux => binding.linux.as_deref(),
    }
}

fn is_safe(chord: &Chord, platform: KeyPlatform) -> bool {
    matches!(chord.key(), ChordKey::Function(_) | ChordKey::Media(_))
        || chord
            .mods_on(platform)
            .iter()
            .any(|held| *held != ChordMod::Shift)
}

fn chord(keys: &str, platform: KeyPlatform) -> Option<Chord> {
    let (rest, last) = match keys.strip_suffix(SEPARATOR) {
        Some(rest) => (rest.strip_suffix(SEPARATOR).unwrap_or(rest), Some(MINUS)),
        None => (keys, None),
    };
    let parts: Vec<&str> = rest
        .split(SEPARATOR)
        .chain(last)
        .map(|part| if part == PRIMARY_NAME { PRIMARY } else { part })
        .collect();
    Chord::parse(&parts.join(CHORD_SEPARATOR))
        .ok()
        .filter(|chord| is_safe(chord, platform))
}

fn plan<'a>(
    wanted: impl Iterator<Item = (QualifiedCommand, &'a KeybindingContribution)>,
    platform: KeyPlatform,
) -> Vec<Planned<'a>> {
    let mut planned: Vec<Planned<'a>> = Vec::new();
    for (command, binding) in wanted {
        let Some(keys) = platform_keys(binding, platform) else {
            continue;
        };
        let chord = chord(keys, platform)
            .ok_or(Conflict::Unreadable)
            .and_then(|chord| {
                let taken = planned.iter().find(|known| {
                    known
                        .chord
                        .as_ref()
                        .is_ok_and(|known| known.same_keys(&chord, platform))
                });
                match taken {
                    Some(known) => Err(Conflict::Taken(known.command.extension.clone())),
                    None => Ok(chord),
                }
            });
        planned.push(Planned {
            command,
            keys,
            chord,
        });
    }
    planned
}

impl Model {
    pub(in crate::shell) fn extension_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let command = plan(self.extensions.shortcuts(), tx.key_platform())
            .into_iter()
            .find(|planned| {
                planned
                    .chord
                    .as_ref()
                    .is_ok_and(|chord| chord.matches_tx(event, tx))
            })
            .map(|planned| planned.command);
        let Some(command) = command else {
            return false;
        };
        if !tx.key_repeat() {
            self.run_extension_command(command);
        }
        true
    }
}

fn note(planned: &Planned, platform: KeyPlatform) -> String {
    let command = &planned.command.command;
    match &planned.chord {
        Ok(chord) => format!("{} · {command}", chord.label_on(platform)),
        Err(Conflict::Unreadable) => format!("{} · {command}. {UNREADABLE}", planned.keys),
        Err(Conflict::Taken(owner)) => {
            format!("{} · {command}. {owner} already uses it.", planned.keys)
        }
    }
}

pub(super) fn notes(host: &Host, id: &ExtensionId, platform: KeyPlatform) -> Vec<String> {
    plan(host.shortcuts(), platform)
        .iter()
        .filter(|planned| planned.command.extension == *id)
        .map(|planned| note(planned, platform))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn binding(keys: &str) -> Result<KeybindingContribution, serde_json::Error> {
        serde_json::from_value(json!({
            "command": "toggle", "macos": keys, "linux": keys, "windows": keys
        }))
    }

    fn command(extension: &str) -> Result<QualifiedCommand, Box<dyn std::error::Error>> {
        Ok(QualifiedCommand {
            extension: extension.parse()?,
            command: "toggle".parse()?,
        })
    }

    #[test]
    fn shortcuts_of_the_manifest_are_read_and_unsafe_ones_refused() {
        let read =
            |keys| chord(keys, KeyPlatform::Mac).map(|chord| chord.label_on(KeyPlatform::Mac));
        assert_eq!(
            chord("ctrl-alt-cmd-p", KeyPlatform::Mac),
            Chord::parse("ctrl+alt+cmd+p").ok()
        );
        assert_eq!(
            chord("secondary-k", KeyPlatform::Linux),
            Chord::parse("mod+k").ok()
        );
        assert!(read("cmd--").is_some());
        for refused in ["p", "shift-p", "-", "", "nothing-like-this"] {
            assert_eq!(read(refused), None, "{refused}");
        }
    }

    #[test]
    fn the_first_extension_keeps_a_shortcut_two_of_them_want() -> TestResult {
        let (same, other) = (binding("ctrl-alt-p")?, binding("alt-ctrl-p")?);
        let wanted = [(command("first")?, &same), (command("second")?, &other)];
        let planned = plan(wanted.into_iter(), KeyPlatform::Linux);
        assert!(planned[0].chord.is_ok());
        assert_eq!(planned[1].chord, Err(Conflict::Taken("first".parse()?)));
        let shown = note(&planned[1], KeyPlatform::Linux);
        assert_eq!(shown, "alt-ctrl-p · toggle. first already uses it.");
        Ok(())
    }
}
