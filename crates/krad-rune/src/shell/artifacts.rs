use super::{Load, Model, Page};
use crate::features::artifacts::{self, Edition};
use krad_domain::ArtifactId;
use krad_protocol::{Answer, ArtifactCommand, Command};
use rune::{El, Tx};

impl Model {
    pub(crate) fn open_artifact(&mut self, artifact: ArtifactId, tx: &mut Tx) {
        self.artifacts.open(artifact);
        self.detail.show_artifacts(tx);
    }

    pub(super) fn artifacts_panel(&self) -> El {
        artifacts::view(&self.artifacts)
    }

    pub(super) fn poll_artifacts(&mut self, tx: &mut Tx) -> bool {
        let chat = self.selected_chat_key();
        let mut changed = self.artifacts.follow(chat.as_ref());
        for news in std::mem::take(&mut self.bridge.artifacts) {
            changed |= self.artifacts.hear(news);
        }
        let is_visible = self.page == Page::Session && self.detail.artifacts_open();
        if is_visible && self.bridge.connected() {
            self.ask_for_artifacts();
        }
        changed |= self.artifacts.poll(tx);
        let wake = self.bridge.waker();
        changed | self.artifacts.painter.poll(is_visible, wake, tx)
    }

    fn ask_for_artifacts(&mut self) {
        let Some(chat) = self.artifacts.chat().cloned() else {
            return;
        };
        if matches!(self.artifacts.listing, Load::Idle) {
            let command = ArtifactCommand::List { chat: chat.clone() };
            self.artifacts.listing =
                self.bridge
                    .ask(Command::Artifact(command), |answer| match answer {
                        Answer::Artifacts { artifacts } => Some(artifacts),
                        _ => None,
                    });
        }
        if let Some(Edition { artifact, version }) = self.artifacts.wanted() {
            let command = ArtifactCommand::Read {
                chat,
                artifact,
                version: Some(version),
            };
            self.artifacts.reading =
                self.bridge
                    .ask(Command::Artifact(command), |answer| match answer {
                        Answer::Artifact { content } => Some(*content),
                        _ => None,
                    });
        }
    }
}
