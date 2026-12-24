use krad_domain::{AcpConfigOptionId, AcpConfigValue, AcpModeId, AcpModelId};

use crate::harness::acp::chat::choices::Choices;
use crate::harness::acp::chat::Ticket;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Asked {
    Mode(AcpModeId),
    Model(AcpModelId),
    Option(AcpConfigOptionId, AcpConfigValue),
}

impl Asked {
    fn replaces(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (Self::Mode(_), Self::Mode(_)) | (Self::Model(_), Self::Model(_)) => true,
            (Self::Option(id, _), Self::Option(earlier, _)) => id == earlier,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Confirmation {
    Mode,
    Model,
    Options,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Pending {
    pub(super) last: Ticket,
    asked: Vec<(Ticket, Asked)>,
    confirmed_mode: Ticket,
    confirmed_model: Ticket,
    confirmed_options: Ticket,
}

impl Pending {
    pub(super) fn ask_mode(&mut self, mode: AcpModeId) {
        self.ask(Asked::Mode(mode));
    }

    pub(super) fn ask_model(&mut self, model: AcpModelId) {
        self.ask(Asked::Model(model));
    }

    pub(super) fn ask_option(&mut self, option: AcpConfigOptionId, value: AcpConfigValue) {
        self.ask(Asked::Option(option, value));
    }

    fn ask(&mut self, asked: Asked) {
        self.last = self.last.next();
        self.asked.retain(|(_, earlier)| !asked.replaces(earlier));
        self.asked.push((self.last, asked));
    }

    pub(super) fn answered(&mut self, ticket: Ticket) {
        self.asked.retain(|(asked, _)| *asked != ticket);
    }

    pub(super) fn is_newest(&mut self, confirmation: Confirmation, ticket: Ticket) -> bool {
        let latest = match confirmation {
            Confirmation::Mode => &mut self.confirmed_mode,
            Confirmation::Model => &mut self.confirmed_model,
            Confirmation::Options => &mut self.confirmed_options,
        };
        let newest = ticket > *latest;
        if newest {
            *latest = ticket;
        }
        newest
    }

    pub(super) fn forget(&mut self) {
        self.asked.clear();
    }

    pub(super) fn over(&self, confirmed: &Choices) -> Choices {
        let mut choices = confirmed.clone();
        for (_, asked) in &self.asked {
            match asked.clone() {
                Asked::Mode(mode) => {
                    choices.mode_is(mode);
                }
                Asked::Model(model) => {
                    choices.model_is(model);
                }
                Asked::Option(option, value) => choices.option_is(&option, value),
            }
        }
        choices
    }
}
