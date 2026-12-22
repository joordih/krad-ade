use krad_domain::{new_session_id, AcpWanted, RewindId, RewindPoint};

use super::planning::Planning;
use super::{ModelWish, WantedModel, Worker};
use crate::acp::chat::opening::{open, OpenFailure, Opening};
use crate::acp::ids::SessionId;
use crate::acp::update::SessionUpdate;
use crate::control::LiveEvent;
use crate::live::LiveSession;
use crate::rewind::{RewindError, RewindRequest, Rewound};

const FIRST_PROMPT: usize = 0;
const SIGN_IN_FIRST_TEXT: &str = "the agent asks to sign in again before it rewinds";

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn note_message(&mut self, update: &SessionUpdate) {
        let (SessionUpdate::AgentMessageChunk(chunk) | SessionUpdate::AgentThoughtChunk(chunk)) =
            update
        else {
            return;
        };
        if let Some(id) = &chunk.message_id {
            self.last_message = Some(RewindId::from(id.as_str()));
        }
    }

    pub(super) fn point_before_prompt(&mut self) -> Option<RewindPoint> {
        if !self.capabilities.cuts_sessions() {
            return None;
        }
        let point = self
            .last_message
            .clone()
            .map_or(RewindPoint::Prompt(self.prompts), RewindPoint::Message);
        self.prompts += 1;
        Some(point)
    }

    pub(super) fn rewind(&mut self, request: &RewindRequest) -> Result<Rewound, RewindError> {
        if !self.capabilities.cuts_sessions() {
            return Err(RewindError::Unsupported);
        }
        if request.scope.restores_files() {
            return Err(RewindError::KeepsFiles);
        }
        if self.prompting > 0 || self.settling > 0 || self.planning == Planning::Asked {
            return Err(RewindError::Busy);
        }
        let session = self.session.clone().ok_or(RewindError::NoSession)?;
        match &request.point {
            RewindPoint::Prompt(FIRST_PROMPT) => {
                Ok(Rewound::Restart(LiveSession::Start(new_session_id())))
            }
            RewindPoint::Message(kept) => self.branch_after(session, kept),
            RewindPoint::Prompt(_) | RewindPoint::Turn(_) => Err(RewindError::UnknownPoint),
        }
    }

    fn branch_after(
        &mut self,
        session: SessionId,
        kept: &RewindId,
    ) -> Result<Rewound, RewindError> {
        let opening = Opening::Fork {
            from: session,
            after: Some(kept.clone()),
        };
        let opened = open(
            &self.connection,
            &self.launch,
            self.capabilities,
            &opening,
            &self.wanted,
        )
        .map_err(|failure| {
            RewindError::Refused(match failure {
                OpenFailure::SignIn => SIGN_IN_FIRST_TEXT.to_owned(),
                OpenFailure::Refused(refused) => refused.to_string(),
                OpenFailure::Failed(error) => self.failure_text(&error),
            })
        })?;
        self.want_current_choices();
        self.last_message = Some(kept.clone());
        self.started(opened);
        Ok(Rewound::InPlace)
    }

    fn want_current_choices(&mut self) {
        self.wanted = AcpWanted {
            mode: self
                .choices
                .modes
                .as_ref()
                .map(|modes| modes.offer.current.clone()),
            options: self
                .choices
                .others
                .iter()
                .map(|option| (option.id.clone(), option.current.clone()))
                .collect(),
            effort: None,
        };
        self.wanted_model = self.choices.models.as_ref().map(|models| WantedModel {
            id: models.offer.current.clone(),
            wish: ModelWish::Preferred,
        });
    }
}
