use futures::channel::oneshot;
use krad_agents::Response;
use krad_chat::ToolAsk;
use krad_domain::{AskAnswer, AttentionKind, ToolDecision};
use krad_protocol::{
    AgentRef, AskId, AskRequest, AskSettlement, ErrorCode, EventKind, PendingAsk, Reply,
};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::reply_with;

const ALREADY_ANSWERED: &str = "the ask was already answered or its caller left";
const NO_SUCH_ASK: &str = "no ask with that id";

pub(crate) const ASK_CLAIM_GRACE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shown {
    Unclaimed { since: Instant },
    Claimed,
}

#[derive(Debug)]
struct Held {
    pending: PendingAsk,
    asked: ToolAsk,
    reply: oneshot::Sender<Response>,
    shown: Shown,
}

#[derive(Debug, Default)]
pub(crate) struct Asks {
    last: AskId,
    held: BTreeMap<AskId, Held>,
}

impl Asks {
    pub(crate) fn hold(
        &mut self,
        agent: AgentRef,
        request: AskRequest,
        reply: oneshot::Sender<Response>,
        outbox: &mut Vec<EventKind>,
    ) -> PendingAsk {
        self.last = self.last.next();
        let asked = ToolAsk::of_hook(
            request.tool.clone(),
            request.input.clone(),
            request.suggestions.clone(),
        );
        let pending = PendingAsk {
            ask: self.last,
            agent,
            request,
            kind: asked.kind.clone(),
            can_allow_always: asked.can_allow_always(),
        };
        outbox.push(EventKind::AskPending(pending.clone()));
        self.held.insert(
            self.last,
            Held {
                pending: pending.clone(),
                asked,
                reply,
                shown: Shown::Unclaimed {
                    since: Instant::now(),
                },
            },
        );
        pending
    }

    pub(crate) fn answer_with(
        &mut self,
        ask: AskId,
        answer: &AskAnswer,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(decision) = self.held.get(&ask).map(|held| held.asked.decision(answer)) else {
            return self.refusal(ask);
        };
        self.answer(ask, &decision, outbox)
    }

    pub(crate) fn answer(
        &mut self,
        ask: AskId,
        decision: &ToolDecision,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(held) = self.held.remove(&ask) else {
            return self.refusal(ask);
        };
        reply_with(held.reply, Response::Decided(decision.clone()));
        outbox.push(EventKind::AskSettled {
            ask,
            settlement: AskSettlement::Answered,
        });
        Reply::Accepted
    }

    pub(crate) fn claim(&mut self, ask: AskId) -> Reply {
        let Some(held) = self.held.get_mut(&ask) else {
            return self.refusal(ask);
        };
        held.shown = Shown::Claimed;
        Reply::Accepted
    }

    fn pass_unclaimed(&mut self, now: Instant, outbox: &mut Vec<EventKind>) {
        let unclaimed: Vec<AskId> = self
            .held
            .iter()
            .filter(|(_, held)| {
                matches!(held.shown, Shown::Unclaimed { since } if now.duration_since(since) >= ASK_CLAIM_GRACE)
            })
            .map(|(ask, _)| *ask)
            .collect();
        for ask in unclaimed {
            self.answer(ask, &ToolDecision::Pass, outbox);
        }
    }

    pub(crate) fn tick(&mut self, outbox: &mut Vec<EventKind>) {
        self.pass_unclaimed(Instant::now(), outbox);
        let left: Vec<AskId> = self
            .held
            .iter()
            .filter(|(_, held)| held.reply.is_canceled())
            .map(|(ask, _)| *ask)
            .collect();
        for ask in left {
            self.held.remove(&ask);
            outbox.push(EventKind::AskSettled {
                ask,
                settlement: AskSettlement::CallerLeft,
            });
        }
    }

    pub(crate) fn front_kind(&self, agent: &AgentRef) -> Option<AttentionKind> {
        self.held
            .values()
            .find(|held| held.pending.agent == *agent)
            .map(|held| held.pending.kind.attention())
    }

    pub(crate) fn pending(&self) -> Vec<PendingAsk> {
        self.held
            .values()
            .map(|held| held.pending.clone())
            .collect()
    }

    fn refusal(&self, ask: AskId) -> Reply {
        let issued = ask > AskId::default() && ask <= self.last;
        let (code, message) = if issued {
            (ErrorCode::AlreadyAnswered, ALREADY_ANSWERED)
        } else {
            (ErrorCode::NotFound, NO_SUCH_ASK)
        };
        Reply::Refused {
            code,
            message: message.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{EnvironmentName, TerminalId};

    fn hold(asks: &mut Asks, outbox: &mut Vec<EventKind>) -> oneshot::Receiver<Response> {
        let (reply, answered) = oneshot::channel();
        let agent = AgentRef {
            environment: EnvironmentName::new("main".to_owned()),
            terminal: TerminalId(4),
        };
        let request = AskRequest {
            tool: "Bash".to_owned(),
            input: serde_json::json!({ "command": "ls" }),
            suggestions: Vec::new(),
            call: None,
        };
        asks.hold(agent, request, reply, outbox);
        answered
    }

    #[test]
    fn an_ask_nobody_shows_is_passed_after_the_grace_and_a_shown_one_waits() {
        let mut asks = Asks::default();
        let mut outbox = Vec::new();
        let mut unshown = hold(&mut asks, &mut outbox);
        let mut shown = hold(&mut asks, &mut outbox);
        assert_eq!(asks.claim(AskId(2)), Reply::Accepted);
        let now = Instant::now();
        asks.pass_unclaimed(now, &mut outbox);
        assert!(matches!(unshown.try_recv(), Ok(None)));
        asks.pass_unclaimed(now + ASK_CLAIM_GRACE, &mut outbox);
        assert!(matches!(
            unshown.try_recv(),
            Ok(Some(Response::Decided(ToolDecision::Pass)))
        ));
        assert!(matches!(shown.try_recv(), Ok(None)));
        assert_eq!(asks.pending().len(), 1);
    }
}
