use crate::runtime::profile::Profile;
use futures::{FutureExt, StreamExt};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{AskKind, AttentionTarget, Timestamp, ATTENTION_HISTORY_LIMIT};
use krad_protocol::{AgentRef, AttentionNotice, ChatAsk, EventKind, Feed, PendingAsk, Snapshot};
use std::collections::HashSet;

mod rules;

pub(crate) struct Signal {
    pub(crate) notice: AttentionNotice,
    pub(crate) session: krad_domain::SessionAttention,
    pub(crate) fresh: bool,
}

const BATCH: usize = 512;
const STOPPED: &str = "The runtime stopped while watching notifications.";

#[derive(PartialEq, Eq)]
enum Request {
    Bus(Box<PendingAsk>),
    Chat(Box<ChatAsk>),
}

#[derive(Default)]
struct Inbox {
    rules: rules::Rules,
    raised: HashSet<AttentionTarget>,
    waiting: Vec<AttentionNotice>,
    pending: Vec<(Request, AttentionNotice)>,
    history: Vec<AttentionNotice>,
}

pub(crate) struct Watch {
    feed: Feeds,
    inbox: Inbox,
}

pub(crate) fn watch(client: &InProcess) -> Watch {
    Watch {
        feed: client.subscribe(None),
        inbox: Inbox::default(),
    }
}

pub(crate) fn format_location(notice: &AttentionNotice, profile: Option<&Profile>) -> String {
    let fallback = notice.target.environment.as_str();
    let Some(env) =
        profile.and_then(|profile| profile.environments.iter().find(|env| env.id == fallback))
    else {
        return fallback.to_owned();
    };
    for group in &env.groups {
        for session in &group.sessions {
            if session
                .panes
                .iter()
                .any(|pane| pane.id == notice.target.terminal)
            {
                return match (group.name.trim(), session.title.trim()) {
                    ("", "") => break,
                    ("", title) => title.to_owned(),
                    (project, "") => project.to_owned(),
                    (project, title) => format!("{project} / {title}"),
                };
            }
        }
    }
    if env.name.trim().is_empty() {
        fallback.to_owned()
    } else if !env.local && !env.host.trim().is_empty() {
        format!("{} · {}", env.name, env.host)
    } else {
        env.name.clone()
    }
}

impl Inbox {
    fn replace(&mut self, snapshot: Snapshot) {
        self.raised.clear();
        self.rules = rules::Rules::from_snapshot(&snapshot);
        self.waiting = snapshot
            .attention
            .waiting
            .into_iter()
            .map(|entry| {
                let title = snapshot
                    .attention
                    .history
                    .iter()
                    .find(|item| item.target == entry.target && item.kind == entry.kind)
                    .map(|item| &item.title)
                    .filter(|title| !title.is_empty())
                    .or_else(|| {
                        snapshot
                            .environments
                            .iter()
                            .find(|env| env.name == entry.target.environment)?
                            .nodes
                            .iter()
                            .find(|node| node.id == entry.target.terminal)
                            .map(|node| &node.title)
                    })
                    .cloned()
                    .unwrap_or_default();
                AttentionNotice {
                    target: entry.target,
                    kind: entry.kind,
                    at: entry.since,
                    title,
                }
            })
            .collect();
        self.history = snapshot.attention.history;
        self.history.truncate(ATTENTION_HISTORY_LIMIT);
        self.pending.clear();
        for ask in snapshot.chats.into_iter().flat_map(|chat| chat.asks) {
            self.chat(ask);
        }
        for ask in snapshot.bus.asks {
            self.bus(ask);
        }
    }

    fn chat(&mut self, ask: ChatAsk) {
        let item = self.notice(&ask.chat, &ask.kind);
        self.pending.push((Request::Chat(Box::new(ask)), item));
    }

    fn bus(&mut self, ask: PendingAsk) {
        let item = self.notice(&ask.agent, &ask.kind);
        self.pending.push((Request::Bus(Box::new(ask)), item));
    }

    fn notice(&self, agent: &AgentRef, kind: &AskKind) -> AttentionNotice {
        let target = AttentionTarget::new(agent.environment.clone(), agent.terminal);
        let at = self
            .waiting
            .iter()
            .find(|item| item.target == target && item.kind == kind.attention())
            .map_or_else(Timestamp::now, |item| item.at);
        AttentionNotice {
            target,
            kind: kind.attention(),
            title: kind.subject(),
            at,
        }
    }

    fn event(&mut self, event: &EventKind) -> bool {
        match event {
            EventKind::AttentionRaised(item) => {
                self.raised.insert(item.target.clone());
                self.waiting.retain(|entry| entry.target != item.target);
                self.waiting.push(item.clone());
                self.history.insert(0, item.clone());
                self.history.truncate(ATTENTION_HISTORY_LIMIT);
            }
            EventKind::AttentionLeft { target } => {
                self.raised.remove(target);
                self.waiting.retain(|entry| &entry.target != target);
            }
            EventKind::AttentionHistoryCleared => {
                self.history.clear();
            }
            EventKind::ChatAsk(ask) => self.chat(ask.clone()),
            EventKind::AskPending(ask) => self.bus(ask.clone()),
            EventKind::AskSettled { ask, .. } => {
                self.pending.retain(
                    |(request, _)| !matches!(request, Request::Bus(item) if item.ask == *ask),
                );
            }
            EventKind::ChatAskSettled { chat, ask } => {
                self.pending.retain(|(request, _)| {
                    !matches!(request, Request::Chat(item) if &item.chat == chat && item.ask == *ask)
                });
            }
            EventKind::ChatClosed { chat } => {
                self.pending.retain(
                    |(request, _)| !matches!(request, Request::Chat(item) if &item.chat == chat),
                );
            }
            _ => return self.rules.update(event),
        }
        true
    }

    fn notices(&self) -> Vec<AttentionNotice> {
        let mut seen = HashSet::new();
        let mut notices: Vec<_> = self
            .pending
            .iter()
            .map(|(_, notice)| notice)
            .chain(&self.waiting)
            .filter(|item| seen.insert((&item.target, item.kind)))
            .cloned()
            .collect();
        notices.sort_by_key(|notice| {
            (
                !notice.kind.waits_for_an_answer(),
                std::cmp::Reverse(notice.at),
            )
        });
        notices
    }

    fn resolved_history(&self) -> Vec<AttentionNotice> {
        let active: HashSet<_> = self
            .pending
            .iter()
            .map(|(_, notice)| (&notice.target, notice.kind))
            .chain(
                self.waiting
                    .iter()
                    .map(|notice| (&notice.target, notice.kind)),
            )
            .collect();
        self.history
            .iter()
            .filter(|item| !active.contains(&(&item.target, item.kind)))
            .cloned()
            .collect()
    }
}

impl Watch {
    pub(crate) fn signals(&self) -> Vec<Signal> {
        self.inbox
            .waiting
            .iter()
            .map(|notice| Signal {
                session: self.inbox.rules.session(&notice.target),
                fresh: self.inbox.raised.contains(&notice.target),
                notice: notice.clone(),
            })
            .collect()
    }

    pub(crate) fn settings(&self) -> krad_domain::AttentionSettings {
        self.inbox.rules.settings
    }

    pub(crate) fn badge_count(&self) -> u32 {
        self.inbox.rules.count(&self.inbox.waiting)
    }

    pub(crate) fn asks(&self) -> Vec<ChatAsk> {
        self.inbox
            .pending
            .iter()
            .filter_map(|(request, _)| match request {
                Request::Chat(ask) => Some(ask.as_ref().clone()),
                Request::Bus(_) => None,
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn bus_asks(&self) -> Vec<PendingAsk> {
        self.inbox
            .pending
            .iter()
            .filter_map(|(request, _)| match request {
                Request::Bus(ask) => Some(ask.as_ref().clone()),
                Request::Chat(_) => None,
            })
            .collect()
    }

    pub(crate) fn history(&self) -> Vec<AttentionNotice> {
        self.inbox.resolved_history()
    }

    #[cfg(test)]
    pub(crate) fn poll(&mut self) -> Result<Option<Vec<AttentionNotice>>, String> {
        self.poll_with(|_| {})
    }

    pub(crate) fn poll_with(
        &mut self,
        mut observe: impl FnMut(&Feed),
    ) -> Result<Option<Vec<AttentionNotice>>, String> {
        self.inbox.raised.clear();
        let mut changed = false;
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.into()),
                Some(Some(item)) => {
                    observe(&item);
                    match item {
                        Feed::Snapshot(snapshot) => {
                            self.inbox.replace(snapshot);
                            changed = true;
                        }
                        Feed::Event(event) => changed |= self.inbox.event(&event.kind),
                    }
                }
            }
        }
        Ok(changed.then(|| self.inbox.notices()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::profile::{Environment, Group, Pane, Session};
    use krad_domain::{
        AgentPreset, AttentionKind, EnvironmentName, NodeKind, Sight, TerminalId, ToolKind,
    };
    use krad_protocol::{
        AskId, AskRequest, AskSettlement, AttentionCommand, ChatAskId, ChatPage, ChatState,
        ChatSummary, Command, Event, Reply, Scope, Seq,
    };
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::time::Duration;

    const TIMEOUT: Duration = Duration::from_secs(3);
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn ask(name: &str, id: u64) -> ChatAsk {
        ChatAsk {
            chat: AgentRef {
                environment: EnvironmentName::new(name.into()),
                terminal: TerminalId(1),
            },
            ask: ChatAskId(id),
            kind: AskKind::Plan {
                plan: "Review the changes".into(),
            },
            can_allow_always: false,
        }
    }

    fn permission_ask(name: &str, id: u64) -> ChatAsk {
        ChatAsk {
            chat: AgentRef {
                environment: EnvironmentName::new(name.into()),
                terminal: TerminalId(1),
            },
            ask: ChatAskId(id),
            kind: AskKind::Permission {
                tool: "Bash".into(),
                kind: ToolKind::Shell,
                summary: "cargo test".into(),
                title: None,
                edit: None,
            },
            can_allow_always: true,
        }
    }

    fn bus_ask(name: &str, id: u64) -> PendingAsk {
        PendingAsk {
            ask: AskId(id),
            agent: AgentRef {
                environment: EnvironmentName::new(name.into()),
                terminal: TerminalId(2),
            },
            request: AskRequest {
                tool: "Bash".into(),
                input: serde_json::json!({ "command": "ls" }),
                suggestions: Vec::new(),
                call: None,
            },
            kind: AskKind::Permission {
                tool: "Bash".into(),
                kind: ToolKind::Shell,
                summary: "ls".into(),
                title: None,
                edit: None,
            },
            can_allow_always: true,
        }
    }

    fn inject(watch: &mut Watch, update: Feed) -> Result<Vec<AttentionNotice>, String> {
        watch.feed = futures::stream::iter([update])
            .chain(futures::stream::pending())
            .boxed();
        watch.poll()?.ok_or_else(|| "No inbox update".into())
    }

    #[test]
    fn offline_runtime_tracks_waiting_across_workspaces_and_dismissal() -> TestResult {
        let client = InProcess::new(Runtime::start(RuntimeSetup::default())?);
        let handle = client.handle();
        let mut inbox = watch(&client);
        let send = |command| {
            handle
                .send(handle.next_request(), Command::Attention(command))
                .wait_timeout(TIMEOUT)
        };
        let first = AttentionTarget::new(EnvironmentName::new("one".into()), TerminalId(1));
        let other = AttentionTarget::new(EnvironmentName::new("two".into()), TerminalId(1));
        for (target, kind) in [
            (first.clone(), AttentionKind::Error),
            (other.clone(), AttentionKind::Finished),
        ] {
            assert_eq!(
                send(AttentionCommand::Raise {
                    target,
                    kind,
                    sight: Sight::Unwatched,
                    title: kind.display_name().into()
                })?,
                Reply::Accepted
            );
        }
        let snapshot = handle.snapshot(Scope::Runtime).wait_timeout(TIMEOUT)?;
        let items = inbox.poll()?.ok_or("missing notices")?;
        assert_eq!(items.len(), 2);
        assert_eq!(inbox.badge_count(), 2);
        assert_eq!(inbox.signals().iter().filter(|s| s.fresh).count(), 2);
        assert_eq!(inbox.history(), Vec::new());
        assert!(items
            .iter()
            .any(|item| item.target == other && item.kind == AttentionKind::Finished));
        assert_eq!(inbox.poll()?, None);
        assert_eq!(
            send(AttentionCommand::Dismiss {
                target: other.clone()
            })?,
            Reply::Accepted
        );
        handle.snapshot(Scope::Runtime).wait_timeout(TIMEOUT)?;
        let remaining = inbox.poll()?.ok_or("missing dismissal")?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(inbox.badge_count(), 1);
        assert_eq!(remaining[0].target, first);
        let history = inbox.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].target, other);
        assert_eq!(send(AttentionCommand::ClearHistory)?, Reply::Accepted);
        handle.snapshot(Scope::Runtime).wait_timeout(TIMEOUT)?;
        let _ = inbox.poll()?;
        assert_eq!(inbox.history(), Vec::new());
        let restored = inject(&mut inbox, Feed::Snapshot(snapshot))?;
        assert_eq!(restored.len(), 2);
        assert_eq!(inbox.badge_count(), 2);
        assert!(!inbox.signals().iter().any(|s| s.fresh));
        assert!(restored
            .iter()
            .all(|item| item.title == item.kind.display_name()));
        Ok(())
    }

    #[test]
    fn pending_asks_refresh_even_when_their_notices_match() -> TestResult {
        let client = InProcess::new(Runtime::start(RuntimeSetup::default())?);
        let mut inbox = watch(&client);
        let mut snapshot = client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(TIMEOUT)?;
        let first = ask("one", 1);
        let second = ask("one", 2);
        snapshot.chats.push(ChatSummary {
            state: ChatState::new(AgentPreset::Codex),
            tail: ChatPage {
                chat: first.chat.clone(),
                len: 0,
                from: 0,
                messages: Vec::new(),
            },
            asks: vec![first.clone()],
        });
        let initial = inject(&mut inbox, Feed::Snapshot(snapshot.clone()))?;
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].title, first.kind.subject());
        let event = |seq, kind| {
            Feed::Event(Event {
                seq: Seq(seq),
                kind,
            })
        };
        assert_eq!(
            inject(&mut inbox, event(1, EventKind::ChatAsk(second.clone())))?,
            initial
        );
        assert_eq!(inbox.asks(), [first.clone(), second.clone()]);
        let perm = permission_ask("one", 3);
        let with_perm = inject(&mut inbox, event(2, EventKind::ChatAsk(perm.clone())))?;
        assert_eq!(with_perm.len(), 2);
        assert_eq!(inbox.asks(), [first.clone(), second.clone(), perm.clone()]);
        let pending_bus = bus_ask("one", 4);
        let with_bus = inject(
            &mut inbox,
            event(3, EventKind::AskPending(pending_bus.clone())),
        )?;
        assert_eq!(with_bus.len(), 3);
        assert_eq!(inbox.bus_asks(), std::slice::from_ref(&pending_bus));
        inject(
            &mut inbox,
            event(
                4,
                EventKind::AskSettled {
                    ask: pending_bus.ask,
                    settlement: AskSettlement::Answered,
                },
            ),
        )?;
        assert_eq!(inbox.bus_asks(), Vec::new());
        inject(
            &mut inbox,
            event(
                5,
                EventKind::ChatAskSettled {
                    chat: first.chat.clone(),
                    ask: first.ask,
                },
            ),
        )?;
        assert_eq!(inbox.asks(), [second, perm]);
        inject(&mut inbox, Feed::Snapshot(snapshot))?;
        assert_eq!(inbox.asks(), std::slice::from_ref(&first));
        assert_eq!(
            inject(
                &mut inbox,
                event(6, EventKind::ChatClosed { chat: first.chat })
            )?,
            Vec::new()
        );
        assert_eq!(inbox.asks(), Vec::new());
        inbox.feed = futures::stream::empty().boxed();
        assert_eq!(inbox.poll(), Err(STOPPED.into()));
        Ok(())
    }

    #[test]
    fn format_location_uses_project_and_session_when_profile_matches() {
        let notice = AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new("local".into()), TerminalId(7)),
            kind: AttentionKind::Permission,
            title: "Run test".into(),
            at: Timestamp::now(),
        };
        assert_eq!(format_location(&notice, None), "local");
        let profile = Profile {
            environments: vec![
                Environment {
                    id: "local".into(),
                    name: "Local".into(),
                    local: true,
                    groups: vec![Group {
                        name: "krad-ade".into(),
                        sessions: vec![Session {
                            title: "runtime-split".into(),
                            panes: vec![Pane {
                                text_scale: krad_domain::TextScale::default(),
                                id: TerminalId(7),
                                cloud: false,
                                title: "worker".into(),
                                kind: NodeKind::Chat,
                                lines: std::sync::Arc::default(),
                                file: None,
                                transcript: None,
                                extension: None,
                            }],
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                Environment {
                    id: "ssh-1".into(),
                    name: "build-01".into(),
                    host: "SSH".into(),
                    local: false,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            format_location(&notice, Some(&profile)),
            "krad-ade / runtime-split"
        );
        let remote = AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new("ssh-1".into()), TerminalId(9)),
            kind: AttentionKind::Error,
            title: "Stopped".into(),
            at: Timestamp::now(),
        };
        assert_eq!(format_location(&remote, Some(&profile)), "build-01 · SSH");
    }
}
