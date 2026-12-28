use super::{Model, Page};
use crate::{
    features::chat::suggest::{Offers, Place},
    features::settings::skills::Place as LibraryPlace,
    ui::Load,
};
use krad_domain::{AgentPreset, SkillSettings};
use rune::Tx;

impl Model {
    pub(super) fn skill_settings(&self) -> SkillSettings {
        match &self.settings {
            Load::Ready(model) => model.applied().skills.clone(),
            _ => SkillSettings::default(),
        }
    }

    pub(super) fn chat_harness(&self) -> Option<AgentPreset> {
        self.chat_key()?;
        self.bridge.context_chat().map(|chat| chat.state.harness)
    }

    pub(super) fn suggest_place(&self) -> Option<Place> {
        Some((self.environment()?.id.clone(), self.group()?.root.clone()))
    }

    pub(super) fn library_place(&self) -> Option<LibraryPlace> {
        Some(LibraryPlace {
            environment: self.environment()?.id.clone(),
            root: self
                .group()
                .map(|group| group.root.clone())
                .filter(|root| krad_domain::is_rooted(root)),
        })
    }

    pub(super) fn poll_suggest(&mut self, tx: &mut Tx) -> bool {
        if self.page == Page::NewChat {
            let offers = Offers {
                place: self.suggest_place(),
                harness: Some(self.start_chat.harness),
                commands: &[],
                settings: self.skill_settings(),
            };
            return self.start_chat.poll_suggest(&offers, &self.bridge, tx);
        }
        if self.chat_key().is_none() {
            return false;
        }
        let shown = self.bridge.context_chat().cloned();
        let offers = Offers {
            place: self.suggest_place(),
            harness: self.chat_harness(),
            commands: shown.as_ref().map_or(&[], |chat| &chat.state.commands),
            settings: self.skill_settings(),
        };
        self.chat.poll_suggest(&offers, &self.bridge, tx)
    }
}
