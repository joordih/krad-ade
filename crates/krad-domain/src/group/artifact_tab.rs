use crate::artifacts::ArtifactId;
use crate::environment::{EnvironmentData, NodeKind};
use crate::ids::{GroupId, TerminalId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactTab {
    pub chat: TerminalId,
    pub artifact: ArtifactId,
}

impl EnvironmentData {
    #[must_use]
    pub fn artifact_tab_of(&self, id: TerminalId) -> Option<&ArtifactTab> {
        self.nodes
            .iter()
            .find(|node| node.id == id)
            .and_then(|node| node.artifact.as_ref())
    }

    pub fn open_artifact_tab(
        &mut self,
        group: Option<GroupId>,
        tab: ArtifactTab,
        title: &str,
    ) -> TerminalId {
        self.open_node_tab(
            group,
            title,
            NodeKind::Artifact,
            tab,
            |node, tab| node.artifact.as_ref() == Some(tab),
            |node, tab| node.artifact = Some(tab),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::EnvironmentName;

    fn sales(chat: u64) -> ArtifactTab {
        ArtifactTab {
            chat: TerminalId(chat),
            artifact: ArtifactId::new("art_4".to_owned()),
        }
    }

    #[test]
    fn opening_the_same_artifact_twice_reveals_one_tab() {
        let mut env = EnvironmentData::empty(EnvironmentName::new("main".to_owned()));
        let first = env.open_artifact_tab(None, sales(2), "Q3 report");
        let again = env.open_artifact_tab(None, sales(2), "Q3 report");
        assert_eq!(first, again);
        assert_eq!(env.artifact_tab_of(first), Some(&sales(2)));
        let other = ArtifactTab {
            artifact: ArtifactId::new("art_5".to_owned()),
            ..sales(2)
        };
        assert_ne!(env.open_artifact_tab(None, other, "Q4 report"), first);
    }

    #[test]
    fn an_artifact_tab_persists_with_its_kind_and_chat() -> serde_json::Result<()> {
        let mut env = EnvironmentData::empty(EnvironmentName::new("main".to_owned()));
        let id = env.open_artifact_tab(None, sales(2), "Q3 report");
        let text = serde_json::to_string(&env)?;
        let back: EnvironmentData = serde_json::from_str(&text)?;
        let node = back.nodes.iter().find(|node| node.id == id);
        assert_eq!(node.map(|node| node.kind), Some(NodeKind::Artifact));
        assert_eq!(node.map(|node| node.title.as_str()), Some("Q3 report"));
        assert_eq!(back.artifact_tab_of(id), Some(&sales(2)));
        Ok(())
    }
}
