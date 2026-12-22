use super::{Action, Model};
use krad_domain::{review::MergeRequestQuery, AgentPreset, EnvironmentName};
use krad_protocol::{
    CodeHostCommand, CodeHostLogin, Command, LoginNews, LoginState, ReviewAct, ReviewAnswered,
    ReviewCommand, ReviewConnection,
};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Target {
    pub(crate) environment: EnvironmentName,
    pub(crate) root: PathBuf,
    pub(crate) harness: AgentPreset,
}

impl Target {
    pub(crate) fn is_at(&self, environment: &EnvironmentName, root: &Path) -> bool {
        self.environment == *environment && self.root == root
    }
}

impl Action {
    pub(crate) fn command(self, target: &Target) -> Command {
        let act = match self {
            Self::SignIn(with) => return Command::CodeHost(CodeHostCommand::SignIn { with }),
            Self::Probe => ReviewAct::Probe,
            Self::Connect => ReviewAct::Connect,
            Self::RefreshList => ReviewAct::List {
                query: MergeRequestQuery::default(),
            },
            Self::Facts { project, iids } => ReviewAct::Facts { project, iids },
            Self::LoadDetail(request) => ReviewAct::Detail { request },
            Self::Write { request, write } => ReviewAct::Write { request, write },
            Self::FixJob { request, job } => ReviewAct::FixJob {
                request,
                job,
                harness: target.harness,
            },
        };
        Command::Review(ReviewCommand {
            environment: target.environment.clone(),
            root: target.root.clone(),
            act,
        })
    }
}

impl Model {
    pub(crate) fn write_pending(&self) -> bool {
        self.writing.is_some() || self.fixing.is_some()
    }

    pub(crate) fn disconnect(&mut self) -> bool {
        if self.offline {
            return false;
        }
        self.confirmation = None;
        self.offline = true;
        self.connection = None;
        self.pending.clear();
        self.fixing = None;
        self.writing = None;
        self.busy = None;
        self.error = None;
        self.notice = None;
        self.undo_write(None);
        self.requests.clear();
        self.detail = None;
        self.facts.clear();
        true
    }

    pub(crate) fn open(&mut self, target: Target) {
        if let Some(current) = &mut self.target {
            if !current.is_at(&target.environment, &target.root) {
                *self = Self::default();
            } else if !self.offline {
                current.harness = target.harness;
                return;
            }
        }
        self.offline = false;
        self.target = Some(target);
        self.queue(Action::Probe);
        self.push(Action::Connect);
    }

    pub(crate) fn take_command(&mut self) -> Option<Command> {
        self.target.as_ref()?;
        let action = self.take_action()?;
        self.target.as_ref().map(|target| action.command(target))
    }

    pub(crate) fn apply_answered(&mut self, answered: ReviewAnswered) -> bool {
        let ours = self
            .target
            .as_ref()
            .is_some_and(|target| target.is_at(&answered.environment, &answered.root));
        if ours {
            self.apply_answer(answered.answer);
        }
        ours
    }

    pub(crate) fn apply_refused(&mut self, message: String) {
        if let Some((_, job)) = &self.fixing {
            self.apply_answer(krad_protocol::ReviewAnswer::Fixed {
                job: *job,
                fix: krad_protocol::FixOutcome::Failed { message },
            });
        } else if self.writing.is_some() {
            self.apply_answer(krad_protocol::ReviewAnswer::Written {
                failure: Some(message),
            });
        } else {
            self.busy = None;
            self.error = Some(message);
        }
    }

    pub(crate) fn apply_login(&mut self, login: &CodeHostLogin) -> bool {
        if self.target.is_none() {
            return false;
        }
        match &login.news {
            Some(LoginNews::SignedIn { .. }) => self.queue(Action::Connect),
            Some(LoginNews::Failed { message }) => {
                self.busy = None;
                self.error = Some(message.clone());
            }
            Some(LoginNews::SignedOut) if self.host == Some(login.host) => {
                self.busy = None;
                self.confirmation = None;
                self.connection = Some(ReviewConnection::SignedOut {
                    reason: format!("Signed out of {}.", super::format::host_label(self.host)),
                });
            }
            Some(LoginNews::SignedOut | LoginNews::Unknown) | None => {
                return self.apply_login_state(&login.state);
            }
        }
        true
    }

    fn apply_login_state(&mut self, state: &LoginState) -> bool {
        self.notice = Some(match state {
            LoginState::WaitingForCode {
                user_code, page, ..
            } => format!("Enter {user_code} at {page} to finish signing in."),
            LoginState::WaitingForBrowser { page } => {
                format!("Finish signing in at {page}.")
            }
            _ => return false,
        });
        true
    }
}

#[cfg(test)]
#[path = "../../../tests/flows/review_operation.rs"]
mod tests;
