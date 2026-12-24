use futures::channel::oneshot;
use krad_agents::{Caller, ErrorCode, Request, Response};
use krad_domain::{
    AttentionKind, AttentionTarget, CloudRunner, EnvironmentName, NodeKind, Prompt, PromptAsker,
    PromptForm, PromptItem, PromptReply, PromptSpec, SessionId, Sight, WhenNobody,
    MAX_PROMPT_TIMEOUT,
};
use krad_protocol::{
    AgentRef, AttentionCommand, CloudNews, PatchAnswer, PromptId, Reply, SentPrompt,
};
use std::collections::BTreeMap;

use crate::attention::prompted::{Channel, Destination};
use crate::runtime::workers::working::{agent, reply_with};
use crate::runtime::Runtime;

const MOVE: &str = "move";
const MOVE_COMMITTED: &str = "move-committed";
const STAY: &str = "stay";
const MOVE_LABEL: &str = "Move it";
const MOVE_ALL_LABEL: &str = "Move it with the uncommitted changes";
const MOVE_COMMITTED_LABEL: &str = "Move it without the uncommitted changes";
const STAY_LABEL: &str = "Stay on this computer";
const EXPLAINED: &str = "It moves when its agents finish their turns, and goes on there.";
const ONLY_CHATS: &str = "Only a chat of a session on this computer can ask to move it";
const IN_CLOUD: &str = "This session already runs on a cloud runner";
const ALREADY_ASKED: &str = "This session already has a move waiting for the user or under way";
const NO_RUNNERS: &str =
    "There is no cloud runner to move to. The user adds one in Settings, Cloud runners";
const WHICH_RUNNER: &str = "Name one of the cloud runners";
const NOT_MOVED: &str = "The session could not move to the cloud runner, so it goes on here";
const LIMIT: &str = "the limit of cloud sessions is reached";
const NO_REMOTE: &str = "the project has no git remote to clone";
const CHANGED: &str = "the session changed before it could move";

#[derive(Clone, Debug)]
struct MoveProposal {
    chat: AgentRef,
    session: SessionId,
    runner: CloudRunner,
    task: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct MoveProposals {
    asked: BTreeMap<PromptId, MoveProposal>,
    agreed: Vec<(MoveProposal, PatchAnswer)>,
    moving: Option<MoveProposal>,
}

impl MoveProposals {
    fn holds(&self, environment: &EnvironmentName, session: SessionId) -> bool {
        self.asked
            .values()
            .chain(self.agreed.iter().map(|(proposal, _)| proposal))
            .chain(&self.moving)
            .any(|held| held.session == session && held.chat.environment == *environment)
    }
}

fn agreed_patch(reply: &PromptReply) -> Option<PatchAnswer> {
    let PromptReply::Chosen { id } = reply else {
        return None;
    };
    match id.as_str() {
        MOVE => Some(PatchAnswer::Bring),
        MOVE_COMMITTED => Some(PatchAnswer::Leave),
        _ => None,
    }
}

fn failure(news: &CloudNews) -> Option<String> {
    Some(match news {
        CloudNews::AtLimit => LIMIT.to_owned(),
        CloudNews::NoRemote => NO_REMOTE.to_owned(),
        CloudNews::NoSession | CloudNews::NoGroup | CloudNews::AlreadyCloud => CHANGED.to_owned(),
        CloudNews::RemoteUnread { error } | CloudNews::NotPrepared { error } => error.clone(),
        CloudNews::RunnerFailed { reason, .. } => reason.clone(),
        _ => return None,
    })
}

fn chosen_runner(runners: &[CloudRunner], named: Option<&str>) -> Result<CloudRunner, Response> {
    let refused = |message: String| Response::error(ErrorCode::NotFound, message);
    let found = match (
        named.map(str::trim).filter(|name| !name.is_empty()),
        runners,
    ) {
        (_, []) => return Err(refused(NO_RUNNERS.to_owned())),
        (None, [only]) => Some(only),
        (None, _) => None,
        (Some(name), _) => runners
            .iter()
            .find(|runner| runner.name.as_str().eq_ignore_ascii_case(name)),
    };
    found.cloned().ok_or_else(|| {
        let known: Vec<&str> = runners.iter().map(|runner| runner.name.as_str()).collect();
        refused(format!("{WHICH_RUNNER}: {}", known.join(", ")))
    })
}

fn choices(has_changes: bool) -> Vec<PromptItem> {
    let stay = PromptItem::new(STAY, STAY_LABEL);
    if has_changes {
        vec![
            PromptItem::new(MOVE, MOVE_ALL_LABEL),
            PromptItem::new(MOVE_COMMITTED, MOVE_COMMITTED_LABEL),
            stay,
        ]
    } else {
        vec![PromptItem::new(MOVE, MOVE_LABEL), stay]
    }
}

impl Runtime {
    pub(in crate::runtime) fn answer_move_proposals(
        &mut self,
        from: Caller,
        request: Request,
        reply: oneshot::Sender<Response>,
    ) -> Option<(Caller, Request, oneshot::Sender<Response>)> {
        let Request::ProposeMove { runner, task } = request else {
            return Some((from, request, reply));
        };
        let answer = match self.move_proposal(&from, runner.as_deref(), task) {
            Ok(proposal) => {
                self.ask_to_move(proposal);
                Response::Noted
            }
            Err(refusal) => refusal,
        };
        reply_with(reply, answer);
        None
    }

    fn move_proposal(
        &self,
        from: &Caller,
        runner: Option<&str>,
        task: Option<String>,
    ) -> Result<MoveProposal, Response> {
        let refused = |message| Response::error(ErrorCode::Forbidden, message);
        let chat = self.asking_agent(from).ok_or_else(|| refused(ONLY_CHATS))?;
        let data = self
            .environments
            .data(&chat.environment)
            .filter(|data| data.host.is_local())
            .ok_or_else(|| refused(ONLY_CHATS))?;
        let is_chat = data
            .nodes
            .iter()
            .any(|node| node.id == chat.terminal && node.kind == NodeKind::Chat);
        let session = data
            .session_of(chat.terminal)
            .and_then(|session| data.session(session))
            .filter(|session| is_chat && session.group.is_some())
            .ok_or_else(|| refused(ONLY_CHATS))?;
        if session.cloud.is_some() {
            return Err(refused(IN_CLOUD));
        }
        if self.moves.holds(&chat.environment, session.id) {
            return Err(Response::error(ErrorCode::Busy, ALREADY_ASKED));
        }
        Ok(MoveProposal {
            session: session.id,
            runner: chosen_runner(&self.settings.current.cloud.runners, runner)?,
            task: task.filter(|task| !task.trim().is_empty()),
            chat,
        })
    }

    fn ask_to_move(&mut self, proposal: MoveProposal) {
        let chat = proposal.chat.clone();
        let data = self.environments.data(&chat.environment);
        let session = data.and_then(|data| data.session(proposal.session));
        let name = session.map_or_else(String::new, |session| session.name.clone());
        let has_changes = data
            .zip(session.and_then(|session| session.group))
            .and_then(|(data, group)| self.git.at(&data.host, &data.group(group)?.root))
            .is_none_or(|git| !git.status.changes.is_empty());
        let detail = match &proposal.task {
            Some(task) => format!("{EXPLAINED}\n\n{task}"),
            None => EXPLAINED.to_owned(),
        };
        let spec = PromptSpec {
            title: format!(
                "Move \u{201c}{name}\u{201d} to {}?",
                proposal.runner.name.as_str()
            ),
            detail: Some(detail),
            form: PromptForm::Choice {
                items: choices(has_changes),
                allow_other: false,
            },
            timeout_secs: MAX_PROMPT_TIMEOUT.as_secs(),
            when_nobody: WhenNobody::Wait,
            asker: PromptAsker::Agent {
                environment: chat.environment.clone(),
                terminal: chat.terminal,
            },
        };
        let prompt = self.prompted.raise(
            spec,
            Destination::Runtime,
            self.subscriber_count,
            self.clock.instant(),
            &mut self.outbox,
        );
        self.moves.asked.insert(prompt, proposal);
        let raise = AttentionCommand::Raise {
            target: AttentionTarget::new(chat.environment.clone(), chat.terminal),
            kind: AttentionKind::Ask,
            sight: Sight::Unwatched,
            title: self.environments.node_title(&chat).unwrap_or_default(),
        };
        self.attention.execute(&raise, &mut self.outbox);
    }

    pub(in crate::runtime) fn answer_prompt(
        &mut self,
        prompt: PromptId,
        reply: PromptReply,
    ) -> Reply {
        let patch = agreed_patch(&reply);
        let answered = self
            .prompted
            .answer(prompt, reply, Channel::Plain, &mut self.outbox);
        if answered == Reply::Accepted {
            let proposal = self.moves.asked.remove(&prompt);
            self.moves.agreed.extend(proposal.zip(patch));
            self.tick_moves();
        }
        answered
    }

    pub(in crate::runtime) fn tick_moves(&mut self) {
        let held = &self.prompted;
        self.moves.asked.retain(|prompt, _| held.is_held(*prompt));
        let gone = self
            .moves
            .moving
            .as_ref()
            .is_some_and(|moving| !self.chats.is_open(&moving.chat));
        if gone {
            self.moves.moving = None;
        }
        if self.moves.moving.is_some() {
            return;
        }
        let ready = self
            .moves
            .agreed
            .iter()
            .position(|(proposal, _)| !self.session_is_busy(proposal));
        let Some(index) = ready else {
            return;
        };
        let (proposal, patch) = self.moves.agreed.remove(index);
        let prompt = proposal.task.as_deref().map(|task| SentPrompt {
            chat: proposal.chat.terminal,
            prompt: Prompt::from(task),
        });
        let place = (proposal.chat.environment.clone(), proposal.session);
        let runner = proposal.runner.id;
        self.moves.moving = Some(proposal);
        self.send_to_cloud(None, place, runner, prompt, Some(patch));
    }

    fn session_is_busy(&self, proposal: &MoveProposal) -> bool {
        let environment = &proposal.chat.environment;
        self.environments
            .data(environment)
            .and_then(|data| data.session(proposal.session))
            .is_some_and(|session| {
                session
                    .tiles()
                    .any(|terminal| self.chats.is_busy(&agent(environment, terminal)))
            })
    }

    pub(super) fn proposed_move_done(&mut self, environment: &EnvironmentName, session: SessionId) {
        self.moves
            .moving
            .take_if(|moving| moving.session == session && moving.chat.environment == *environment);
    }

    pub(super) fn tell_failed_move(&mut self, news: &CloudNews) {
        let Some(reason) = failure(news) else {
            return;
        };
        let Some(moving) = self.moves.moving.take() else {
            return;
        };
        let told = Prompt::from(format!("{NOT_MOVED}: {reason}"));
        self.with_chat_work(|chats, work| chats.send_prompt(&moving.chat, told, work));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{CloudRunnerId, OfflineWebhooks};
    use std::error::Error;

    fn runner(id: u64, name: &str) -> Result<CloudRunner, Box<dyn Error>> {
        Ok(CloudRunner {
            id: CloudRunnerId(id),
            name: name.parse()?,
            destination: name.parse()?,
            offline_webhooks: OfflineWebhooks::default(),
        })
    }

    #[test]
    fn the_only_runner_needs_no_name_and_a_wrong_name_lists_them() -> Result<(), Box<dyn Error>> {
        let both = [runner(1, "forge")?, runner(2, "attic")?];
        assert_eq!(chosen_runner(&both[..1], None), Ok(both[0].clone()));
        assert_eq!(chosen_runner(&both, Some(" Attic ")), Ok(both[1].clone()));
        let listed = Err(Response::error(
            ErrorCode::NotFound,
            format!("{WHICH_RUNNER}: forge, attic"),
        ));
        assert_eq!(chosen_runner(&both, None), listed);
        assert_eq!(chosen_runner(&both, Some("cellar")), listed);
        assert_eq!(
            chosen_runner(&[], None),
            Err(Response::error(ErrorCode::NotFound, NO_RUNNERS))
        );
        Ok(())
    }

    #[test]
    fn only_a_move_choice_agrees_and_it_says_what_to_bring() {
        let chosen = |id: &str| agreed_patch(&PromptReply::Chosen { id: id.to_owned() });
        assert_eq!(chosen(MOVE), Some(PatchAnswer::Bring));
        assert_eq!(chosen(MOVE_COMMITTED), Some(PatchAnswer::Leave));
        assert_eq!(chosen(STAY), None);
        assert_eq!(choices(false).len(), 2);
        assert_eq!(choices(true).len(), 3);
    }
}
