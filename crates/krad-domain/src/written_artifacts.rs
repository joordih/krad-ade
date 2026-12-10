use serde::{Deserialize, Serialize};

use crate::artifacts::ArtifactId;
use crate::chat_log::ChatTurn;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WrittenArtifact {
    pub turn: ChatTurn,
    pub artifact: ArtifactId,
    pub version: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct WrittenArtifacts(Vec<WrittenArtifact>);

impl WrittenArtifacts {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&mut self, turn: ChatTurn, artifact: &ArtifactId, version: u64) {
        self.0
            .retain(|written| written.turn != turn || written.artifact != *artifact);
        self.0.push(WrittenArtifact {
            turn,
            artifact: artifact.clone(),
            version,
        });
    }

    pub fn on_turn(&self, turn: ChatTurn) -> impl Iterator<Item = &WrittenArtifact> {
        self.0.iter().filter(move |written| written.turn == turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmark::TurnPrint;

    fn turn(question: &str, repeat: u32) -> ChatTurn {
        ChatTurn {
            turn: TurnPrint::from(question),
            repeat,
        }
    }

    fn art(id: &str) -> ArtifactId {
        ArtifactId::new(id.to_owned())
    }

    #[test]
    fn a_turn_keeps_only_the_newest_version_of_each_artifact() {
        let mut written = WrittenArtifacts::default();
        written.record(turn("Build the report", 0), &art("art_4"), 1);
        written.record(turn("Build the report", 0), &art("art_4"), 2);
        written.record(turn("Build the report", 0), &art("art_5"), 1);
        let kept: Vec<_> = written.on_turn(turn("Build the report", 0)).collect();
        assert_eq!(kept.len(), 2);
        assert_eq!(
            kept[0],
            &WrittenArtifact {
                turn: turn("Build the report", 0),
                artifact: art("art_4"),
                version: 2,
            }
        );
        assert_eq!(kept[1].artifact, art("art_5"));
    }

    #[test]
    fn a_repeated_question_keeps_its_own_artifacts() {
        let mut written = WrittenArtifacts::default();
        written.record(turn("Report", 0), &art("art_4"), 1);
        written.record(turn("Report", 1), &art("art_5"), 1);
        assert_eq!(written.on_turn(turn("Report", 0)).count(), 1);
        assert_eq!(
            written
                .on_turn(turn("Report", 1))
                .map(|written| written.artifact.as_str())
                .collect::<Vec<_>>(),
            vec!["art_5"]
        );
        assert_eq!(written.on_turn(turn("Other", 0)).count(), 0);
    }

    #[test]
    fn a_record_survives_a_round_trip_and_older_records_stay_empty() -> serde_json::Result<()> {
        let mut written = WrittenArtifacts::default();
        written.record(turn("Build the report", 2), &art("art_4"), 7);
        let text = serde_json::to_string(&written)?;
        let back: WrittenArtifacts = serde_json::from_str(&text)?;
        assert_eq!(back, written);
        let older: WrittenArtifacts = serde_json::from_str("[]")?;
        assert!(older.is_empty());
        Ok(())
    }
}
