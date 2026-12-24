use futures::channel::oneshot;
use krad_agents::{Caller, Incoming, Request, Response};
use krad_domain::agents_api::ResolvedQuery;
use krad_domain::{
    complete_target, resolve_target, EnvironmentData, EnvironmentName, GroupId, NodeKind,
    Resolution, SessionId, TargetCandidate, TargetId, TargetKind, TargetQuery, TerminalId,
};

use crate::kraddies::kraddie_infos;
use crate::runtime::{refused, AnswerSink, Runtime, UNSUPPORTED_COMMAND};
use krad_protocol::{Answer, ErrorCode, Reply, TargetCommand};

const AUTOMATION_SEPARATOR: char = '/';

fn resolved(candidates: &[TargetCandidate], query: &str) -> Resolution {
    query
        .parse::<TargetQuery>()
        .map_or(Resolution::NotFound, |parsed| {
            resolve_target(candidates, &parsed)
        })
}

fn reply_with(reply: oneshot::Sender<Response>, response: Response) {
    if reply.send(response).is_err() {
        tracing::trace!("a target request left before its answer");
    }
}

fn position(index: usize) -> Option<u32> {
    u32::try_from(index + 1).ok()
}

#[derive(Clone, Copy)]
struct Seat {
    session: Option<SessionId>,
    group: Option<GroupId>,
}

impl Seat {
    fn of(data: &EnvironmentData, terminal: TerminalId) -> Self {
        Self {
            session: data.session_of(terminal),
            group: data.group_of(terminal).map(|group| group.id),
        }
    }
}

fn terminal_candidates(data: &EnvironmentData, seat: Option<Seat>) -> Vec<TargetCandidate> {
    let order: Vec<TerminalId> = seat
        .and_then(|seat| seat.session)
        .and_then(|session| data.sessions.iter().find(|known| known.id == session))
        .map_or_default(|session| session.tiles().collect());
    data.nodes
        .iter()
        .filter(|node| {
            node.file.is_none() && matches!(node.kind, NodeKind::Terminal | NodeKind::Chat)
        })
        .map(|node| TargetCandidate {
            kind: TargetKind::Terminal,
            id: TargetId::Number(node.id.as_u64()),
            label: node.title.clone(),
            environment: Some(data.name.as_str().to_owned()),
            position: order
                .iter()
                .position(|tile| *tile == node.id)
                .and_then(position),
        })
        .collect()
}

fn session_candidates(data: &EnvironmentData, seat: Option<Seat>) -> Vec<TargetCandidate> {
    let in_group: Vec<SessionId> = seat.map_or_default(|seat| {
        data.sessions_of(seat.group)
            .map(|session| session.id)
            .collect()
    });
    data.sessions
        .iter()
        .map(|session| TargetCandidate {
            kind: TargetKind::Session,
            id: TargetId::Number(session.id.as_u64()),
            label: session.name.clone(),
            environment: Some(data.name.as_str().to_owned()),
            position: in_group
                .iter()
                .position(|known| *known == session.id)
                .and_then(position),
        })
        .collect()
}

impl Runtime {
    pub(in crate::runtime) fn execute_target(
        &mut self,
        command: TargetCommand,
        sink: AnswerSink,
    ) -> Reply {
        let answer = match command {
            TargetCommand::Resolve { kinds, queries } => {
                let candidates = self.target_candidates(&Caller::Client, &kinds);
                Answer::Targets {
                    resolved: queries
                        .iter()
                        .map(|query| resolved(&candidates, query))
                        .collect(),
                }
            }
            TargetCommand::Complete { kinds, prefix } => {
                let candidates = self.target_candidates(&Caller::Client, &kinds);
                Answer::Completions {
                    completions: complete_target(&candidates, &prefix),
                }
            }
            TargetCommand::Unknown => return refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND),
        };
        sink.deliver(answer);
        Reply::Accepted
    }

    pub(in crate::runtime) fn answer_target_requests(
        &mut self,
        incoming: Incoming,
    ) -> Option<Incoming> {
        let (Request::Resolve { kinds, .. } | Request::Complete { kinds, .. }) = &incoming.request
        else {
            return Some(incoming);
        };
        let candidates = self.target_candidates(&incoming.from, kinds);
        let response = match incoming.request {
            Request::Resolve { queries, .. } => Response::Resolved(
                queries
                    .into_iter()
                    .map(|query| ResolvedQuery {
                        resolution: resolved(&candidates, &query),
                        query,
                    })
                    .collect(),
            ),
            Request::Complete { prefix, .. } => {
                Response::Completions(complete_target(&candidates, &prefix))
            }
            _ => return None,
        };
        reply_with(incoming.reply, response);
        None
    }

    pub(super) fn target_candidates(
        &self,
        from: &Caller,
        kinds: &[TargetKind],
    ) -> Vec<TargetCandidate> {
        let (scope, seat_terminal) = match from {
            Caller::Terminal(terminal) => (
                Some(EnvironmentName::new(terminal.environment.clone())),
                Some(TerminalId(terminal.terminal)),
            ),
            Caller::Lead(lead) => (Some(EnvironmentName::new(lead.environment.clone())), None),
            Caller::Git(_) | Caller::Client => (None, None),
        };
        let environments: Vec<&EnvironmentData> = self
            .environments
            .iter()
            .filter(|data| scope.as_ref().is_none_or(|scope| data.name == *scope))
            .collect();
        kinds
            .iter()
            .flat_map(|kind| match kind {
                TargetKind::Terminal => environments
                    .iter()
                    .flat_map(|data| {
                        terminal_candidates(data, seat_terminal.map(|id| Seat::of(data, id)))
                    })
                    .collect(),
                TargetKind::Session => environments
                    .iter()
                    .flat_map(|data| {
                        session_candidates(data, seat_terminal.map(|id| Seat::of(data, id)))
                    })
                    .collect(),
                TargetKind::Group => environments
                    .iter()
                    .flat_map(|data| data.group_targets())
                    .collect(),
                TargetKind::Environment => environments
                    .iter()
                    .enumerate()
                    .map(|(index, data)| TargetCandidate {
                        kind: TargetKind::Environment,
                        id: TargetId::Name(data.name.as_str().to_owned()),
                        label: data.name.as_str().to_owned(),
                        environment: None,
                        position: position(index),
                    })
                    .collect(),
                TargetKind::Kraddie => self.kraddie_candidates(),
                TargetKind::Automation => self.automation_candidates(),
            })
            .collect()
    }

    fn kraddie_candidates(&self) -> Vec<TargetCandidate> {
        kraddie_infos(&self.kraddies, &self.settings.current.acp)
            .into_iter()
            .enumerate()
            .map(|(index, kraddie)| TargetCandidate {
                kind: TargetKind::Kraddie,
                id: TargetId::Name(kraddie.id),
                label: kraddie.name,
                environment: None,
                position: position(index),
            })
            .collect()
    }

    fn automation_candidates(&self) -> Vec<TargetCandidate> {
        self.kraddies
            .automation_infos()
            .into_iter()
            .enumerate()
            .map(|(index, automation)| TargetCandidate {
                kind: TargetKind::Automation,
                id: TargetId::Name(format!(
                    "{}{AUTOMATION_SEPARATOR}{}",
                    automation.kraddie, automation.name
                )),
                label: automation.name,
                environment: None,
                position: position(index),
            })
            .collect()
    }
}
