use agent_client_protocol_schema::v1::{
    AuthenticateRequest, SetSessionConfigOptionRequest, SetSessionModeRequest,
};
use krad_domain::{
    AcpAuthMethodId, AcpConfigOptionId, AcpConfigValue, AcpEffort, AcpModeId, AcpModelId, Effort,
    PermissionMode,
};
use tracing::{debug, info};

use super::{Flow, Worker, SIGN_IN_FAILED_TEXT, SIGN_IN_TIMEOUT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModelWish {
    Preferred,
    Asked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WantedModel {
    pub(super) id: AcpModelId,
    pub(super) wish: ModelWish,
}

const NO_MODELS_TEXT: &str =
    "the agent offers no models to choose from, so it keeps its own instead of";
const MODEL_NOT_OFFERED_TEXT: &str = "the agent does not offer the model";
use crate::harness::acp::chat::choices::{switch_on, Setter};
use crate::harness::acp::chat::opening::auth_methods;
use crate::harness::acp::chat::{settle_later, Answered, Ticket};
use crate::harness::acp::config;
use crate::harness::acp::connection::AcpError;
use crate::harness::acp::ids::{auth_method_id, mode_id};
use crate::harness::acp::setup::SetSessionModelRequest;
use crate::live::control::{AcpEvent, LiveEvent};

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn choose_wanted(&mut self) -> Vec<Ticket> {
        let wanted = std::mem::take(&mut self.wanted);
        let permission = self.wanted_permission.take();
        let mode = wanted.mode.or_else(|| self.mode_for(permission?));
        let mut settling = Vec::new();
        if mode.is_some_and(|mode| self.choose_mode(mode)) {
            settling.push(self.pending.last);
        }
        let mut asked = wanted.options;
        let effort = wanted
            .effort
            .map_or_default(|effort| AcpEffort::choose(&self.choices.others, effort));
        let unasked: Vec<(AcpConfigOptionId, AcpConfigValue)> = effort
            .into_iter()
            .filter(|(option, _)| !asked.iter().any(|(taken, _)| taken == option))
            .collect();
        asked.extend(unasked);
        for (option, value) in asked {
            if self.choose_option(&option, value) {
                settling.push(self.pending.last);
            }
        }
        settling
    }

    fn mode_for(&self, permission: PermissionMode) -> Option<AcpModeId> {
        let modes = self.choices.modes.as_ref()?;
        modes.offer.for_permission(permission).cloned()
    }

    pub(super) fn choose_permission(&mut self, permission: PermissionMode) {
        if self.session.is_none() {
            self.wanted.mode = None;
            self.wanted_permission = Some(permission);
            return;
        }
        if let Some(mode) = self.mode_for(permission) {
            self.choose_mode(mode);
        } else {
            debug!("the ACP agent has no mode for that permission");
        }
    }

    pub(super) fn choose_effort(&mut self, effort: Option<Effort>) {
        if self.session.is_none() {
            self.wanted.effort = effort;
            return;
        }
        let Some(effort) = effort else {
            return;
        };
        for (option, value) in AcpEffort::choose(&self.choices.others, effort) {
            self.choose_option(&option, value);
        }
    }

    pub(super) fn choose_mode(&mut self, mode: AcpModeId) -> bool {
        let Some(session) = self.session.clone() else {
            return false;
        };
        let Some(modes) = self.choices.modes.as_ref() else {
            debug!("the ACP agent offers no modes");
            return false;
        };
        if modes.offer.current == mode
            || !modes
                .offer
                .available
                .iter()
                .any(|offered| offered.id == mode)
        {
            debug!("the ACP agent already runs that mode or does not offer it");
            return false;
        }
        let setter = modes.setter.clone();
        self.pending.ask_mode(mode.clone());
        let ticket = self.pending.last;
        self.show_choices();
        match setter {
            Setter::Method => {
                let pending = self
                    .connection
                    .set_mode(&SetSessionModeRequest::new(session, mode_id(&mode)));
                settle_later(pending, &self.inbound, move |set| {
                    Answered::ModeSet(ticket, mode, set)
                });
            }
            Setter::Config(config_id) => self.configure_select(session, &config_id, mode.0),
        }
        true
    }

    pub(super) fn choose_model(&mut self, wanted: WantedModel) -> bool {
        let Some(session) = self.session.clone() else {
            self.wanted_model = Some(wanted);
            return false;
        };
        let Some(models) = self.choices.models.as_ref() else {
            self.unoffered(&wanted, NO_MODELS_TEXT);
            return false;
        };
        let Some(model) = models
            .offer
            .answering(&wanted.id.0)
            .map(|model| model.id.clone())
        else {
            self.unoffered(&wanted, MODEL_NOT_OFFERED_TEXT);
            return false;
        };
        if model == models.offer.current {
            debug!("the ACP agent already runs the chosen model");
            return false;
        }
        let setter = models.setter.clone();
        self.pending.ask_model(model.clone());
        let ticket = self.pending.last;
        self.show_choices();
        match setter {
            Setter::Method => {
                let pending = self.connection.set_model(&SetSessionModelRequest {
                    session_id: session,
                    model_id: model.clone(),
                });
                settle_later(pending, &self.inbound, move |set| {
                    Answered::ModelSet(ticket, model, set)
                });
            }
            Setter::Config(config_id) => self.configure_select(session, &config_id, model.0),
        }
        info!("asked the ACP agent for the chosen model");
        true
    }

    fn unoffered(&mut self, wanted: &WantedModel, reason: &str) {
        match wanted.wish {
            ModelWish::Asked => self.notice(format!("{reason} {}", wanted.id.0)),
            ModelWish::Preferred => {
                debug!("the ACP agent does not offer the preferred model, so it keeps its own");
            }
        }
    }

    pub(super) fn choose_option(
        &mut self,
        option: &AcpConfigOptionId,
        value: AcpConfigValue,
    ) -> bool {
        let Some(session) = self.session.clone() else {
            return false;
        };
        if !self.choices.offers_other(option, &value) {
            debug!("the ACP agent does not offer that choice");
            return false;
        }
        if self.choices.other_is_already(option, &value) {
            debug!("the ACP agent already runs that choice");
            return false;
        }
        if self.choices.is_boolean(option) {
            let Some(on) = switch_on(&value) else {
                debug!("the ACP agent asked for an invalid boolean value");
                return false;
            };
            self.asked_option(option, value);
            self.configure_boolean(session, option, on);
        } else {
            self.asked_option(option, value.clone());
            self.configure_select(session, option, value.0);
        }
        true
    }

    fn asked_option(&mut self, option: &AcpConfigOptionId, value: AcpConfigValue) {
        self.pending.ask_option(option.clone(), value);
        self.show_choices();
    }

    fn configure_select(
        &self,
        session: agent_client_protocol_schema::v1::SessionId,
        config_id: &AcpConfigOptionId,
        value: String,
    ) {
        self.configure(&config::set_select(session, config_id, value));
    }

    fn configure_boolean(
        &self,
        session: agent_client_protocol_schema::v1::SessionId,
        config_id: &AcpConfigOptionId,
        value: bool,
    ) {
        self.configure(&config::set_boolean(session, config_id, value));
    }

    fn configure(&self, request: &SetSessionConfigOptionRequest) {
        let pending = self.connection.set_config_option(request);
        let ticket = self.pending.last;
        settle_later(pending, &self.inbound, move |configured| {
            Answered::Configured(ticket, configured)
        });
    }

    pub(super) fn sign_in(&mut self, method: AcpAuthMethodId) -> Flow {
        let Some(opening) = self.signing_in.clone() else {
            debug!("a sign-in came while the ACP agent did not ask for one");
            return Flow::Go;
        };
        let pending = self
            .connection
            .authenticate(&AuthenticateRequest::new(auth_method_id(method)));
        let signed = self.wait_open_timeout(&pending, SIGN_IN_TIMEOUT);
        match signed {
            Ok(_) => {
                self.signing_in = None;
                self.open(opening)
            }
            Err(super::opening::OpenError::Stopped) => {
                self.signing_in = None;
                Flow::Stop
            }
            Err(super::opening::OpenError::Acp(AcpError::Refused(refusal))) => {
                self.notice(format!("{SIGN_IN_FAILED_TEXT}: {refusal}"));
                let methods = auth_methods(&self.methods);
                (self.sink)(LiveEvent::Acp(AcpEvent::SignInNeeded(methods)));
                Flow::Go
            }
            Err(super::opening::OpenError::Acp(error)) => {
                self.signing_in = None;
                let text = self.failure_text(&error);
                self.stop_with_error(text);
                Flow::Stop
            }
        }
    }
}
