use krad_domain::{AcpConfigOptionId, AcpConfigValue, AcpModeId, AcpModelId};

use crate::acp::chat::choices::Choices;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Pending {
    mode: Option<AcpModeId>,
    model: Option<AcpModelId>,
    options: Vec<(AcpConfigOptionId, AcpConfigValue)>,
    pub(super) unanswered: usize,
}

impl Pending {
    pub(super) fn ask_mode(&mut self, mode: AcpModeId) {
        self.mode = Some(mode);
        self.unanswered += 1;
    }

    pub(super) fn ask_model(&mut self, model: AcpModelId) {
        self.model = Some(model);
        self.unanswered += 1;
    }

    pub(super) fn ask_option(&mut self, option: AcpConfigOptionId, value: AcpConfigValue) {
        self.options.retain(|(asked, _)| *asked != option);
        self.options.push((option, value));
        self.unanswered += 1;
    }

    pub(super) fn answered(&mut self) {
        self.unanswered = self.unanswered.saturating_sub(1);
        if self.unanswered == 0 {
            *self = Self::default();
        }
    }

    pub(super) fn over(&self, confirmed: &Choices) -> Choices {
        let mut choices = confirmed.clone();
        if let Some(mode) = self.mode.clone() {
            choices.mode_is(mode);
        }
        if let Some(model) = self.model.clone() {
            choices.model_is(model);
        }
        for (option, value) in &self.options {
            choices.option_is(option, value.clone());
        }
        choices
    }
}
