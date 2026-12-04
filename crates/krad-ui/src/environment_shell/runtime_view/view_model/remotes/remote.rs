use krad_client::{Cursor, RuntimeClient};
use krad_domain::{AgentPreset, EnvironmentName, ModelOffer};
use krad_protocol::{
    hosted_summaries, AgentRef, AskId, ChatFacts, Event, EventKind, HostedSummary, Problem,
    ProblemScope, Seq, Snapshot,
};
use krad_runtime::LineStop;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::SystemTime;

use super::super::super::super::harness_models::ModelsMirror;
use super::super::super::{ChatMirrors, EnvironmentsMirror};
use super::backoff::Backoff;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::environment_shell) enum RunnerReach {
    Connecting,
    Connected { build: String },
}

#[derive(Clone, Copy, Default)]
struct ChatHeard {
    seq: Option<Seq>,
    at: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::environment_shell) struct HostedFailure {
    pub(in crate::environment_shell) slug: String,
    pub(in crate::environment_shell) message: String,
}

#[derive(Default)]
pub(in crate::environment_shell) struct Folded {
    pub(in crate::environment_shell) changed: bool,
    pub(in crate::environment_shell) failure: Option<HostedFailure>,
}

pub(in crate::environment_shell) struct RemoteRuntime {
    pub(in crate::environment_shell) reach: RunnerReach,
    pub(in crate::environment_shell) environments: EnvironmentsMirror,
    pub(in crate::environment_shell) asks: BTreeSet<AskId>,
    pub(in crate::environment_shell) chats: ChatMirrors,
    chats_heard: HashMap<AgentRef, ChatHeard>,
    pub(in crate::environment_shell) hosted: Vec<HostedSummary>,
    pub(in crate::environment_shell) models: ModelsMirror,
    pub(super) client: Option<Arc<dyn RuntimeClient>>,
    pub(super) stop: Option<LineStop>,
    pub(super) cursor: Cursor,
    pub(super) backoff: Backoff,
    pub(super) connection: u64,
}

impl Drop for RemoteRuntime {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl RemoteRuntime {
    pub(super) fn new(connection: u64) -> Self {
        Self {
            reach: RunnerReach::Connecting,
            environments: EnvironmentsMirror::default(),
            asks: BTreeSet::new(),
            chats: ChatMirrors::default(),
            chats_heard: HashMap::new(),
            hosted: Vec::new(),
            models: ModelsMirror::default(),
            client: None,
            stop: None,
            cursor: Cursor::default(),
            backoff: Backoff::default(),
            connection,
        }
    }

    pub(in crate::environment_shell) fn offers(
        &self,
        environment: &EnvironmentName,
        harness: AgentPreset,
    ) -> &[ModelOffer] {
        self.environments
            .all()
            .iter()
            .find(|data| data.name == *environment)
            .map_or(&[], |data| self.models.of(&data.host, harness))
    }

    pub(super) fn let_go(&mut self) {
        self.client = None;
        if let Some(stop) = self.stop.take() {
            stop.stop();
        }
    }

    pub(super) fn adopt(&mut self, snapshot: Snapshot) {
        self.environments.replace(snapshot.environments);
        self.models.replace(snapshot.models.listed);
        self.asks = snapshot
            .bus
            .asks
            .iter()
            .map(|pending| pending.ask)
            .collect();
        self.chats_heard = snapshot
            .hosted
            .iter()
            .flat_map(|summary| {
                summary.chats.iter().map(|chat| {
                    let id = AgentRef {
                        environment: summary.environment.clone(),
                        terminal: chat.target.terminal,
                    };
                    let heard = ChatHeard {
                        seq: chat.seq,
                        at: chat.last_activity,
                    };
                    (id, heard)
                })
            })
            .collect();
        self.chats.replace(snapshot.chats);
    }

    pub(super) fn fold(&mut self, event: Event) -> Folded {
        let Event { seq, kind } = event;
        if self.environments.heard(&kind) {
            return Folded {
                changed: true,
                failure: None,
            };
        }
        let changed = match kind {
            EventKind::ModelsListed { listed, .. } => {
                self.models.apply(listed);
                true
            }
            EventKind::AskPending(pending) => self.asks.insert(pending.ask),
            EventKind::AskSettled { ask, .. } => self.asks.remove(&ask),
            EventKind::Problem(Problem {
                scope: ProblemScope::CloudSession { slug },
                message,
                ..
            }) => {
                return Folded {
                    changed: false,
                    failure: Some(HostedFailure { slug, message }),
                };
            }
            kind => self.fold_chat(seq, &kind),
        };
        Folded {
            changed,
            failure: None,
        }
    }

    fn fold_chat(&mut self, seq: Seq, kind: &EventKind) -> bool {
        if !self.chats.heard(kind) {
            return false;
        }
        let Some(chat) = kind.chat() else {
            return true;
        };
        if matches!(kind, EventKind::ChatClosed { .. }) {
            self.chats_heard.remove(chat);
            return true;
        }
        let heard = ChatHeard {
            seq: Some(seq),
            at: Some(SystemTime::now()),
        };
        self.chats_heard.insert(chat.clone(), heard);
        true
    }

    pub(super) fn refresh_hosted(&mut self) {
        let chats = &self.chats;
        let chats_heard = &self.chats_heard;
        self.hosted = self
            .environments
            .all()
            .iter()
            .flat_map(|data| {
                hosted_summaries(data, |terminal| {
                    let id = AgentRef {
                        environment: data.name.clone(),
                        terminal,
                    };
                    let mirror = chats.get(&id)?;
                    let heard = chats_heard.get(&id).copied().unwrap_or_default();
                    Some(ChatFacts {
                        state: &mirror.state,
                        asks: mirror.asks.len(),
                        last_activity: heard.at,
                        seq: heard.seq,
                    })
                })
            })
            .collect();
    }
}
