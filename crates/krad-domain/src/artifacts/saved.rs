use super::{ArtifactId, ArtifactInfo, ArtifactVersion, InvalidArtifact};
use crate::agent_tools::krad_tool;
use std::fmt;
use std::str::FromStr;

const SAVED: &str = "Saved artifact ";
const TITLE_START: &str = " \"";
const TITLE_END: &str = "\", version ";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ArtifactTool {
    Create,
    Update,
    Read,
}

impl ArtifactTool {
    pub const ALL: [Self; 3] = [Self::Create, Self::Update, Self::Read];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Create => "create_artifact",
            Self::Update => "update_artifact",
            Self::Read => "read_artifact",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    #[must_use]
    pub fn called(name: &str) -> Option<Self> {
        Self::named(krad_tool(name)?)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SavedArtifact(pub ArtifactInfo);

impl fmt::Display for SavedArtifact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(ArtifactInfo { id, title, latest }) = self;
        write!(
            formatter,
            "{SAVED}{id}{TITLE_START}{title}{TITLE_END}{latest}"
        )
    }
}

impl FromStr for SavedArtifact {
    type Err = InvalidArtifact;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let parts = || {
            let (id, rest) = text.trim().strip_prefix(SAVED)?.split_once(TITLE_START)?;
            let (title, latest) = rest.rsplit_once(TITLE_END)?;
            Some((id.parse().ok()?, title, latest.parse().ok()?))
        };
        let (id, title, latest) = parts().ok_or(InvalidArtifact::Notice)?;
        Ok(Self(ArtifactInfo {
            id: ArtifactId(id),
            title: title.parse()?,
            latest: ArtifactVersion(latest),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_artifact_is_read_back_from_its_notice() -> Result<(), InvalidArtifact> {
        for title in ["Sales", "The \"big\" one", "a\", version 9"] {
            let saved = SavedArtifact(ArtifactInfo {
                id: ArtifactId(12),
                title: title.parse()?,
                latest: ArtifactVersion(3),
            });
            assert_eq!(saved.to_string().parse(), Ok(saved));
        }
        Ok(())
    }

    #[test]
    fn other_text_is_not_a_saved_artifact() {
        for text in [
            "",
            "Saved artifact",
            "Saved artifact x \"Sales\", version 1",
        ] {
            assert_eq!(
                text.parse::<SavedArtifact>(),
                Err(InvalidArtifact::Notice),
                "{text}"
            );
        }
    }

    #[test]
    fn only_the_tools_of_krad_are_artifact_tools() {
        assert_eq!(
            ArtifactTool::called("mcp__krad_code__update_artifact"),
            Some(ArtifactTool::Update)
        );
        assert_eq!(ArtifactTool::called("mcp__other__update_artifact"), None);
    }
}
