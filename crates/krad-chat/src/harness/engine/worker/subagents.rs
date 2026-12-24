use krad_domain::{ChatEvent, PermissionMode, Prompt, ToolCall, ToolUseId, UsageReport};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use super::{Inbound, Phase, Setup, Start, Worker};
use crate::harness::engine::agent::{self, Task, MAX_SUBAGENTS};
use crate::harness::engine::call::EngineCall;
use crate::harness::engine::policy::Allowed;
use crate::harness::engine::session::SessionFile;
use crate::harness::engine::subagents::{subagent_files, write_meta};
use crate::harness::engine::tools::Ran;
use crate::harness::engine::wire::{answer_text, Message};
use crate::live::control::{AskAnswer, AskKind, LiveEvent, ToolAsk};
use crate::live::responder::Responder;
use crate::live::{new_session_id, Order};
use krad_domain::SubagentMeta;

const ASK_ID_SEPARATOR: char = '/';

pub(crate) enum SubagentNews {
    Asked(Box<ToolAsk>),
    Spent(UsageReport),
    Finished(Ran),
}

struct Queued {
    call: String,
    task: Task,
    row: ToolCall,
}

struct RoutedAsk {
    call: String,
    inner: String,
}

#[derive(Default)]
pub(super) struct Subagents {
    queued: VecDeque<Queued>,
    running: HashMap<String, Sender<Inbound>>,
    reports: HashMap<String, Ran>,
    asks: HashMap<String, RoutedAsk>,
}

impl Subagents {
    pub(super) fn take_report(&mut self, call: &str) -> Option<Ran> {
        self.reports.remove(call)
    }

    pub(super) fn route(&mut self, call: &str, kind: &AskKind, answer: &AskAnswer) -> bool {
        let Some(routed) = self.asks.remove(call) else {
            return false;
        };
        if let Some(orders) = self.running.get(&routed.call) {
            let inner = ToolAsk {
                responder: Responder::Engine { call: routed.inner },
                kind: kind.clone(),
            };
            orders
                .send(Inbound::Order(Order::Answer(
                    Box::new(inner),
                    answer.clone(),
                )))
                .unwrap_or_default();
        }
        true
    }

    fn tell(&self, order: impl Fn() -> Order) {
        for orders in self.running.values() {
            orders.send(Inbound::Order(order())).unwrap_or_default();
        }
    }
}

impl Drop for Subagents {
    fn drop(&mut self) {
        self.tell(|| Order::Interrupt);
    }
}

fn meta(call: &str, task: &Task, finished: bool) -> SubagentMeta {
    SubagentMeta {
        tool_use_id: ToolUseId::from(call),
        agent_type: None,
        description: Some(task.description.clone()),
        finished,
    }
}

fn run_subagent(
    start: Start,
    allowed: Allowed,
    own: Sender<Inbound>,
    inbox: &Receiver<Inbound>,
    parent: Sender<Inbound>,
    call: String,
) -> Ran {
    let (failures, failed) = channel();
    let sink = move |event: LiveEvent| match event {
        LiveEvent::Ask(ask) => parent
            .send(Inbound::Subagent {
                call: call.clone(),
                news: SubagentNews::Asked(ask),
            })
            .unwrap_or_default(),
        LiveEvent::Spent(report) => parent
            .send(Inbound::Subagent {
                call: call.clone(),
                news: SubagentNews::Spent(report),
            })
            .unwrap_or_default(),
        LiveEvent::Chat(ChatEvent::Error(error)) => failures.send(error).unwrap_or_default(),
        LiveEvent::Chat(_)
        | LiveEvent::Withdrawn(_)
        | LiveEvent::Answered { .. }
        | LiveEvent::Ready(_)
        | LiveEvent::Usage(_)
        | LiveEvent::Limit(_)
        | LiveEvent::Notice(_)
        | LiveEvent::Titled(_)
        | LiveEvent::Rewound(_)
        | LiveEvent::Refused(_)
        | LiveEvent::UserMessage(_)
        | LiveEvent::ReplayEnded
        | LiveEvent::Acp(_) => {}
    };
    let mut worker = Worker::subagent(start, sink, own, allowed);
    worker.run(inbox);
    let (content, failed) = agent::report(worker.last_answer(), failed.try_iter().last());
    Ran {
        content,
        failed,
        edit: None,
    }
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn last_answer(&self) -> Option<String> {
        let Some(Message::Assistant { blocks, .. }) = self.messages.last() else {
            return None;
        };
        let text = answer_text(blocks);
        (!text.trim().is_empty()).then_some(text)
    }

    pub(super) fn tell_subagents(&self, mode: PermissionMode) {
        if let Phase::Tools(batch) = &self.phase {
            batch.subagents.tell(|| Order::Mode(mode));
        }
    }

    pub(super) fn start_subagents(&mut self) {
        let Phase::Tools(batch) = &mut self.phase else {
            return;
        };
        let workspace = &self.setup.workspace;
        let tasks: Vec<Queued> = batch
            .calls
            .iter()
            .filter_map(|call| {
                let parsed = EngineCall::parse(call);
                let row = parsed.row(&call.id, workspace);
                match parsed {
                    EngineCall::Agent(Ok(task)) => Some(Queued {
                        call: call.id.clone(),
                        task,
                        row,
                    }),
                    _ => None,
                }
            })
            .collect();
        batch.subagents.queued.extend(tasks);
        self.launch_queued();
    }

    fn launch_queued(&mut self) {
        loop {
            let Phase::Tools(batch) = &mut self.phase else {
                return;
            };
            if batch.subagents.running.len() >= MAX_SUBAGENTS {
                return;
            }
            let Some(queued) = batch.subagents.queued.pop_front() else {
                return;
            };
            self.launch(queued);
        }
    }

    fn subagent_start(&self, session: SessionFile) -> Start {
        Start {
            setup: Setup {
                system: agent::system(&self.setup.system),
                tools: agent::tools(&self.setup.tools),
                ..self.setup.clone()
            },
            session,
            messages: Vec::new(),
            model: self.model.clone(),
            effort: self.effort,
            mode: self.mode,
            snapshots: self.snapshots.clone(),
            prompts: 0,
            turn: self.turn,
        }
    }

    fn launch(&mut self, Queued { call, task, row }: Queued) {
        self.emit(ChatEvent::Tool(row));
        let files = subagent_files(&self.session.subagents, &call);
        let opened = SessionFile::create(&files.record, new_session_id()).and_then(|session| {
            write_meta(&files, &meta(&call, &task, false))?;
            Ok::<_, io::Error>(session)
        });
        let start = opened.map(|session| self.subagent_start(session));
        let Phase::Tools(batch) = &mut self.phase else {
            return;
        };
        let start = match start {
            Ok(start) => start,
            Err(error) => {
                let failed = Ran {
                    content: error.to_string(),
                    failed: true,
                    edit: None,
                };
                batch.subagents.reports.insert(call, failed);
                return;
            }
        };
        let (orders, inbox) = channel();
        orders
            .send(Inbound::Order(Order::Send(Prompt::from(
                task.prompt.as_str(),
            ))))
            .unwrap_or_default();
        batch.subagents.running.insert(call.clone(), orders.clone());
        let allowed = self.allowed.clone();
        let parent = self.inbound.clone();
        thread::spawn(move || {
            let report = run_subagent(start, allowed, orders, &inbox, parent.clone(), call.clone());
            write_meta(&files, &meta(&call, &task, true)).unwrap_or_default();
            parent
                .send(Inbound::Subagent {
                    call,
                    news: SubagentNews::Finished(report),
                })
                .unwrap_or_default();
        });
    }

    pub(super) fn subagent_news(&mut self, call: String, news: SubagentNews) {
        let Phase::Tools(batch) = &mut self.phase else {
            return;
        };
        if !batch.subagents.running.contains_key(&call) {
            return;
        }
        match news {
            SubagentNews::Asked(mut ask) => {
                let Responder::Engine { call: asked } = &mut ask.responder else {
                    return;
                };
                let outer = format!("{call}{ASK_ID_SEPARATOR}{asked}");
                let inner = std::mem::replace(asked, outer.clone());
                batch
                    .subagents
                    .asks
                    .insert(outer, RoutedAsk { call, inner });
                (self.sink)(LiveEvent::Ask(ask));
            }
            SubagentNews::Spent(report) => (self.sink)(LiveEvent::Spent(report)),
            SubagentNews::Finished(report) => {
                batch.subagents.running.remove(&call);
                batch.subagents.asks.retain(|_, routed| routed.call != call);
                batch.subagents.reports.insert(call, report);
                self.launch_queued();
                if let Phase::Tools(batch) = &self.phase {
                    if batch.waits_on_subagent() {
                        self.advance_batch();
                    }
                }
            }
        }
    }
}
