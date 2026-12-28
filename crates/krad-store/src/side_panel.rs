use crate::config_dir::config_dir;
use crate::layout::write_atomically;
use serde::{Deserialize, Serialize};
use std::io::{Error, ErrorKind};
use std::path::PathBuf;

const SIDE_PANEL_FILE_NAME: &str = "side-panel.json";
const NO_CONFIG_DIR: &str = "no config directory";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideTab {
    Changes,
    Terminal,
    Agents,
    Artifacts,
    Context,
    Files,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileView {
    #[default]
    Tree,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSort {
    #[default]
    Name,
    NameReversed,
    Status,
    Kind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileArrangement {
    pub view: FileView,
    pub sort: FileSort,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidePanelChoice {
    pub open: Vec<SideTab>,
    pub current: Option<SideTab>,
    pub shown: bool,
    pub files: FileArrangement,
}

impl Default for SidePanelChoice {
    fn default() -> Self {
        Self {
            open: vec![SideTab::Changes, SideTab::Terminal],
            current: Some(SideTab::Changes),
            shown: false,
            files: FileArrangement::default(),
        }
    }
}

impl SidePanelChoice {
    #[must_use]
    pub fn current(&self) -> Option<SideTab> {
        self.current
            .filter(|tab| self.open.contains(tab))
            .or_else(|| self.open.first().copied())
    }

    pub fn show(&mut self, tab: SideTab) {
        if !self.open.contains(&tab) {
            self.open.push(tab);
        }
        self.current = Some(tab);
    }

    pub fn close(&mut self, tab: SideTab) {
        let Some(at) = self.open.iter().position(|open| *open == tab) else {
            return;
        };
        let current = self.current();
        self.open.remove(at);
        self.current = if current == Some(tab) {
            self.open.get(at).or(self.open.last()).copied()
        } else {
            current
        };
    }
}

fn side_panel_file_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(SIDE_PANEL_FILE_NAME))
}

#[must_use]
pub fn read_side_panel() -> SidePanelChoice {
    side_panel_file_path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// # Errors
///
/// Fails when there is no config folder, or it cannot be written.
pub fn write_side_panel(choice: &SidePanelChoice) -> std::io::Result<()> {
    let path =
        side_panel_file_path().ok_or_else(|| Error::new(ErrorKind::NotFound, NO_CONFIG_DIR))?;
    let bytes = serde_json::to_vec_pretty(choice)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    write_atomically(&path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_current_tab_moves_to_its_neighbour_and_the_choice_survives_a_round_trip(
    ) -> serde_json::Result<()> {
        let mut choice = SidePanelChoice::default();
        choice.show(SideTab::Agents);
        choice.close(SideTab::Changes);
        assert_eq!(choice.current(), Some(SideTab::Agents));
        choice.close(SideTab::Agents);
        assert_eq!(choice.current(), Some(SideTab::Terminal));
        let bytes = serde_json::to_vec(&choice)?;
        assert_eq!(serde_json::from_slice::<SidePanelChoice>(&bytes)?, choice);
        choice.close(SideTab::Terminal);
        assert_eq!(choice.current(), None);
        Ok(())
    }

    #[test]
    fn a_choice_saved_before_files_could_be_arranged_still_reads() -> serde_json::Result<()> {
        let old = r#"{"open":["changes","agents"],"current":"agents","shown":true}"#;
        let choice: SidePanelChoice = serde_json::from_str(old)?;
        assert_eq!(choice.current(), Some(SideTab::Agents));
        assert_eq!(choice.files, FileArrangement::default());
        Ok(())
    }
}
