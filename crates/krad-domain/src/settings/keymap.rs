use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserKeymap(pub Vec<KeymapSection>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeymapSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    pub bindings: BTreeMap<String, String>,
}

impl UserKeymap {
    pub fn bindings(&self) -> impl Iterator<Item = (Option<&str>, &str, &str)> {
        self.0.iter().flat_map(|section| {
            section.bindings.iter().map(|(keys, command)| {
                (section.context.as_deref(), keys.as_str(), command.as_str())
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keymap_file_lists_sections_of_key_to_command() -> Result<(), serde_json::Error> {
        let keymap: UserKeymap = serde_json::from_str(
            r#"[{"bindings":{"cmd-k":"palette.toggle"}},{"context":"KradTerminal","bindings":{"cmd-d":"terminal.split"}}]"#,
        )?;
        let listed: Vec<(Option<&str>, &str, &str)> = keymap.bindings().collect();
        assert_eq!(
            listed,
            [
                (None, "cmd-k", "palette.toggle"),
                (Some("KradTerminal"), "cmd-d", "terminal.split"),
            ]
        );
        Ok(())
    }
}
