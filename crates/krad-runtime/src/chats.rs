mod acp;
mod answers;
mod backend;
mod brief;
mod buffers;
mod chat;
mod checkpoints;
mod cloud;
mod digest_source;
mod handoff;
mod heard;
pub use handoff::ChatHandoff;
mod history;
mod mcp_prep;
mod mentions;
mod moving;
mod queue;
mod quota;
mod resolve;
mod subagents_read;
mod summary;
mod transcript_tail;
mod workers;

use krad_chat::{LiveChat, LiveSession};
use krad_domain::{
    AcpAgentId, AcpAuthMethodId, AcpAuthStatus, AcpModeId, AgentPreset, AttentionKind,
    AttentionTarget, ChatMessage, CloudPlacement, CloudRunnerId, GitObjectId, Host,
    McpProjectTrust, ModelOffer, Prompt, RewindPoint, UsageReport,
};
use krad_host::HostLink;
use krad_protocol::{AgentRef, ChatAskId, ChatCommand, ErrorCode, EventKind, Reply, UsageNews};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use crate::cloud::runs::CloudRuns;
use crate::environments::Environments;
use crate::harnesses::adapters::AcpAdapters;
use crate::harnesses::gateway::GatewayReached;
use crate::harnesses::opencode::OpencodeServers;
use crate::harnesses::usage::Usage;
use crate::input::Input;
use crate::jobs::Jobs;
use crate::runtime::refused;
use acp::AcpChoice;
pub(crate) use acp::AcpSecretsRead;
use backend::ensure_live;
pub(crate) use backend::resolve_once;
pub use backend::{runs_in_runtime, ChatLaunch};
pub use brief::{ChatBrief, ChatRole, PreparedLaunch};
pub(crate) use buffers::{EditorBuffers, OfferedBuffers};
use chat::{Chat, HistoryWait};
pub(crate) use checkpoints::ChatCheckpoint;
pub(crate) use digest_source::DigestSource;
pub(crate) use history::{ChatEarlier, ChatOpening};
use krad_store::{acp_transcript_file, AcpTranscripts};
pub(crate) use mcp_prep::{McpLaunched, McpRead};
use mentions::MentionIndexes;
pub(crate) use mentions::{FilesIndexed, MentionQuery};
use queue::{ChatQueue, Heard};
pub(crate) use resolve::LaunchFacts;
pub(crate) use subagents_read::read_subagents;
use summary::asks_of;
pub(crate) use transcript_tail::read_tail;
pub(crate) use workers::Launch;

const CHAT_PAGE: usize = 64;
pub(crate) const UNKNOWN_CHAT: &str = "no chat with this id";
const NOT_ACP: &str = "only an ACP agent's chat takes this command";
const NOT_STARTED: &str = "the agent has not started yet";

#[derive(Clone, Debug)]
pub struct ChatPlace {
    pub host: Host,
    pub link: HostLink,
    pub root: Option<PathBuf>,
    pub cloud: Option<CloudPlacement>,
}

pub struct ChatStart {
    pub harness: AgentPreset,
    pub brief: ChatBrief,
    pub prepared: Option<PreparedLaunch>,
    pub session: LiveSession,
    pub messages: Vec<ChatMessage>,
    pub queued: Vec<Prompt>,
    pub notices: Vec<String>,
}

impl std::fmt::Debug for ChatStart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChatStart")
            .field("harness", &self.harness)
            .field("brief", &self.brief)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub(crate) enum ChatEffect {
    RaiseAsk {
        chat: AgentRef,
        ask: ChatAskId,
        kind: AttentionKind,
    },
    ReconcileAsks {
        chat: AgentRef,
    },
    Usage {
        host: Host,
        harness: AgentPreset,
        news: UsageNews,
    },
    Models {
        host: Host,
        harness: AgentPreset,
        models: Vec<ModelOffer>,
    },
    McpTrust {
        folder: PathBuf,
        trust: McpProjectTrust,
    },
    Spent {
        chat: AgentRef,
        report: UsageReport,
    },
    Checkpointed {
        chat: AgentRef,
        point: RewindPoint,
        checkpoint: GitObjectId,
    },
    Titled {
        chat: AgentRef,
        title: String,
    },
    AcpModeRuns {
        chat: AgentRef,
        mode: AcpModeId,
    },
    AcpTitled {
        chat: AgentRef,
        request: u64,
        title: String,
    },
    AcpAuth {
        host: Host,
        agent: AcpAgentId,
        status: AcpAuthStatus,
        can_logout: bool,
    },
}

#[derive(Default)]
pub(crate) struct Retired {
    lives: Mutex<Vec<LiveChat>>,
}

impl Retired {
    pub(super) fn add(&self, live: LiveChat) {
        let Some(live) = live.retire() else {
            return;
        };
        let mut lives = self.lives.lock().unwrap_or_else(PoisonError::into_inner);
        lives.retain(LiveChat::is_alive);
        lives.push(live);
    }

    fn take(&self) -> Vec<LiveChat> {
        std::mem::take(&mut *self.lives.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub(crate) struct Shutdown {
    deadline: Instant,
    lives: Vec<LiveChat>,
}

impl Shutdown {
    pub(crate) const fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            lives: Vec::new(),
        }
    }

    pub(crate) fn retire(&mut self, live: LiveChat) {
        if let Some(live) = live.retire() {
            self.lives.push(live);
        }
    }

    pub(crate) fn finish(self) {
        for live in &self.lives {
            live.wait_stopped(self.deadline);
        }
        for live in &self.lives {
            live.kill();
        }
    }
}

pub(crate) struct Chats {
    open: HashMap<AgentRef, Chat>,
    retired: Arc<Retired>,
    transcripts: Option<AcpTranscripts>,
    queue: ChatQueue,
    heard: Receiver<Heard>,
    next_ask: u64,
    next_generation: u64,
    ended: Vec<DigestSource>,
    pub(crate) mentions: MentionIndexes,
}

impl std::fmt::Debug for Chats {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Chats")
            .field("open", &self.open.len())
            .finish_non_exhaustive()
    }
}

pub(crate) struct ChatWork<'a> {
    pub(crate) jobs: &'a Jobs,
    pub(crate) cloud: &'a mut CloudRuns,
    pub(crate) adapters: &'a mut AcpAdapters,
    pub(crate) gateway: Option<GatewayReached<'a>>,
    pub(crate) opencode: &'a mut OpencodeServers,
    pub(crate) outbox: &'a mut Vec<EventKind>,
    pub(crate) effects: &'a mut Vec<ChatEffect>,
    pub(crate) usage: &'a Usage,
    pub(crate) facts: LaunchFacts<'a>,
}

impl Chats {
    pub(crate) fn forget_transcript(&self, chat: &AgentRef) {
        let (Some(transcripts), Some(file)) = (
            self.transcripts.as_ref(),
            acp_transcript_file(&chat.environment, chat.terminal),
        ) else {
            return;
        };
        transcripts.forget(file);
    }

    pub(crate) fn new(wake: SyncSender<Input>) -> Self {
        let (queue, heard) = ChatQueue::open(wake);
        Self {
            open: HashMap::new(),
            retired: Arc::new(Retired::default()),
            transcripts: AcpTranscripts::spawn(),
            queue,
            heard,
            next_ask: 0,
            next_generation: 0,
            ended: Vec::new(),
            mentions: MentionIndexes::default(),
        }
    }

    fn next_generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }

    #[tracing::instrument(skip_all, fields(environment = id.environment.as_str(), chat = id.terminal.0))]
    pub(crate) fn open(&mut self, id: &AgentRef, start: ChatStart, work: &mut ChatWork<'_>) {
        if self.rejoin(id, work.outbox) {
            if let Some(chat) = self.open.get_mut(id) {
                chat.allow_import_retry();
            }
            self.flush(id, work);
            return;
        }
        self.launch_chat(id, start, None, work);
    }

    fn launch_chat(
        &mut self,
        id: &AgentRef,
        start: ChatStart,
        previous: Option<&Chat>,
        work: &mut ChatWork<'_>,
    ) {
        if !runs_in_runtime(start.harness) {
            tracing::warn!("a chat the runtime cannot run was handed to it");
            return;
        }
        let place = match &start.prepared {
            Some(prepared) => Some(prepared.place.clone()),
            None => work.facts.place(id),
        };
        let Some(place) = place else {
            tracing::warn!("a chat of an environment the runtime does not know was handed to it");
            return;
        };
        let mut chat = Chat::new(id.clone(), start, place, Arc::clone(&self.retired));
        chat.opened = self.next_generation();
        if chat.acp.is_some() {
            chat.transcript = acp_transcript_file(&id.environment, id.terminal)
                .and_then(|file| self.transcripts.as_ref()?.transcript(file));
            chat.forked_from = forked_transcript(&chat, work.facts.environments);
            if let (Some(transcript), Some(source)) = (&chat.transcript, &chat.forked_from) {
                transcript.start_from(source.clone());
            }
        }
        if let Some(previous) = previous {
            // Subscribers already hold these messages. Opening again resets their mirrors.
            chat.shown = previous.shown.clone();
            chat.origin = previous.origin;
            chat.tell_state(work.outbox);
        } else {
            work.outbox.push(EventKind::ChatOpened {
                chat: id.clone(),
                state: Box::new(chat.state()),
            });
        }
        history::read(&mut chat, work);
        tracing::info!("chat opened in the runtime");
        self.open.insert(id.clone(), chat);
        self.flush(id, work);
    }

    pub(crate) fn messages(&self, id: &AgentRef) -> Option<Vec<ChatMessage>> {
        self.open.get(id).map(|chat| chat.messages.clone())
    }

    pub(crate) fn close(&mut self, id: &AgentRef, outbox: &mut Vec<EventKind>) {
        let Some(mut chat) = self.open.remove(id) else {
            return;
        };
        chat.retire_live(outbox);
        self.ended.push(DigestSource::from(&chat));
        outbox.push(EventKind::ChatClosed { chat: id.clone() });
    }

    pub(crate) fn retire(&self, live: LiveChat) {
        self.retired.add(live);
    }

    pub(crate) fn shutdown(&mut self, shutdown: &mut Shutdown, outbox: &mut Vec<EventKind>) {
        for chat in self.open.values_mut() {
            chat.resolve_pending_answers(outbox);
            if let Some(live) = chat.live.take() {
                shutdown.retire(live);
            }
        }
        for live in self.retired.take() {
            shutdown.retire(live);
        }
    }

    pub(crate) fn close_environment(&mut self, environment: &str, outbox: &mut Vec<EventKind>) {
        let closing: Vec<AgentRef> = self
            .open
            .keys()
            .filter(|id| id.environment.as_str() == environment)
            .cloned()
            .collect();
        for id in closing {
            self.close(&id, outbox);
        }
    }

    pub(crate) fn execute(
        &mut self,
        command: ChatCommand,
        work: &mut ChatWork<'_>,
    ) -> Option<Reply> {
        let id = command.chat().cloned()?;
        if !self.open.contains_key(&id) {
            return Some(refused(ErrorCode::NotFound, UNKNOWN_CHAT));
        }
        let reply = match command {
            ChatCommand::Send { prompt, .. } | ChatCommand::Queue { prompt, .. } => {
                self.queue_prompt(&id, prompt)
            }
            ChatCommand::Unqueue { index, .. } => self.unqueue(&id, index),
            ChatCommand::SendNow { index, .. } => self.send_now(&id, index, work.outbox),
            ChatCommand::ShowEarlier { .. } => self.show_earlier(&id, work.jobs),
            ChatCommand::Interrupt { .. } => {
                let (reply, changed) = self.interrupt(&id, work.outbox);
                if changed {
                    work.effects
                        .push(ChatEffect::ReconcileAsks { chat: id.clone() });
                }
                reply
            }
            ChatCommand::Rewind {
                index,
                prompt,
                scope,
                ..
            } => self.rewind(&id, (index, prompt), scope, work.outbox),
            ChatCommand::SetModel { model, .. } => self.set_model(&id, model),
            ChatCommand::SetEffort { effort, .. } => self.set_effort(&id, effort),
            ChatCommand::SetPermissionMode { mode, .. } => self.set_permission_mode(&id, mode),
            ChatCommand::SetThinking { thinking, .. } => self.set_thinking(&id, thinking),
            ChatCommand::AnswerAsk { ask, answer, .. } => self.answer(&id, ask, &answer, work),
            ChatCommand::AnswerQuestion { ask, answers, .. } => {
                self.answer(&id, ask, &krad_domain::AskAnswer::Answers(answers), work)
            }
            ChatCommand::ApprovePlan { ask, mode, .. } => self.answer(
                &id,
                ask,
                &krad_domain::AskAnswer::ApprovePlan { mode },
                work,
            ),
            ChatCommand::SetAcpMode { mode, .. } => self.choose_acp(&id, AcpChoice::Mode(mode)),
            ChatCommand::SetAcpOption { option, value, .. } => {
                self.choose_acp(&id, AcpChoice::Option(option, value))
            }
            ChatCommand::SignIn { method, .. } => self.sign_in(&id, method),
            ChatCommand::TrustMcp { trust, .. } => self.trust_mcp(&id, trust, work),
            ChatCommand::CancelQuotaWait { .. } => self.cancel_quota_wait(&id),
            ChatCommand::Open { .. }
            | ChatCommand::Close { .. }
            | ChatCommand::Page { .. }
            | ChatCommand::Mentions { .. }
            | ChatCommand::ForgetMentions
            | ChatCommand::Transcript { .. }
            | ChatCommand::Subagents { .. }
            | ChatCommand::History { .. }
            | ChatCommand::AcpSessions { .. }
            | ChatCommand::DeleteAcpSession { .. }
            | ChatCommand::AcpAuthStatus { .. }
            | ChatCommand::AcpLogout { .. }
            | ChatCommand::AttachImage { .. }
            | ChatCommand::ForgetImages { .. }
            | ChatCommand::ForgetTranscript { .. }
            | ChatCommand::ReadImage { .. }
            | ChatCommand::Unknown => return None,
        };
        self.flush(&id, work);
        Some(reply)
    }

    pub(crate) fn acp_secrets_read(&mut self, read: AcpSecretsRead, work: &mut ChatWork<'_>) {
        let Some(acp) = self
            .open
            .get_mut(&read.chat)
            .filter(|chat| chat.opened == read.opened)
            .and_then(|chat| chat.acp.as_mut())
        else {
            return;
        };
        acp.secrets_read(read.read);
        self.flush(&read.chat, work);
    }

    pub(crate) fn acp_mode(&self, id: &AgentRef) -> Option<AcpModeId> {
        self.open.get(id)?.acp.as_ref()?.mode().cloned()
    }

    fn choose_acp(&mut self, id: &AgentRef, choice: AcpChoice) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        let Some(acp) = chat.acp.as_mut() else {
            return refused(ErrorCode::Unsupported, NOT_ACP);
        };
        acp.chose(&choice);
        if let AcpChoice::Mode(mode) = &choice {
            chat.choices.permission_mode = mode.permission();
        }
        if let Some(live) = chat.live.as_ref().filter(|live| live.is_alive()) {
            acp::tell(live, choice);
        }
        Reply::Accepted
    }

    fn sign_in(&mut self, id: &AgentRef, method: AcpAuthMethodId) -> Reply {
        let Some(chat) = self.open.get(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        if chat.acp.is_none() {
            return refused(ErrorCode::Unsupported, NOT_ACP);
        }
        let Some(live) = chat.live() else {
            return refused(ErrorCode::NotFound, NOT_STARTED);
        };
        live.sign_in(method);
        Reply::Accepted
    }

    pub(crate) fn opencode_ready(&mut self, host: &Host, work: &mut ChatWork<'_>) {
        for chat in self.open.values_mut() {
            if chat.history == HistoryWait::ForServer && chat.place.host == *host {
                chat.history = HistoryWait::No;
                history::read(chat, work);
            }
        }
        self.flush_all(work);
    }

    pub(crate) fn cloud_ready(&mut self, runner: CloudRunnerId, work: &mut ChatWork<'_>) {
        for chat in self.open.values_mut() {
            let on_runner = chat
                .place
                .cloud
                .as_ref()
                .is_some_and(|placement| placement.runner == runner);
            if on_runner && chat.history != HistoryWait::No {
                chat.history = HistoryWait::No;
                history::read(chat, work);
            }
        }
        self.flush_all(work);
    }

    pub(crate) fn runner_problem(
        &mut self,
        runner: CloudRunnerId,
        problem: &str,
        outbox: &mut Vec<EventKind>,
    ) {
        for chat in self.open.values_mut().filter(|chat| {
            chat.place
                .cloud
                .as_ref()
                .is_some_and(|placement| placement.runner == runner)
        }) {
            chat.problem = Some(problem.to_owned());
            chat.tell_state(outbox);
        }
    }

    pub(crate) fn flush_all(&mut self, work: &mut ChatWork<'_>) {
        for chat in self.open.values_mut() {
            history::host_reached(chat, work);
        }
        let open: Vec<AgentRef> = self.open.keys().cloned().collect();
        for id in open {
            self.flush(&id, work);
        }
    }

    pub(crate) fn flush(&mut self, id: &AgentRef, work: &mut ChatWork<'_>) {
        let generation = self.next_generation + 1;
        let Some(chat) = self.open.get_mut(id) else {
            return;
        };
        let wants_import = chat.can_start_import();
        let has_work = chat.has_work();
        let rewinds = chat.waits_to_rewind();
        if (has_work || wants_import || rewinds) && ensure_live(chat, &self.queue, generation, work)
        {
            if chat.generation == generation {
                self.next_generation = generation;
            }
            if rewinds {
                chat.start_rewind();
            } else if !chat.holds_prompts() {
                let batch = chat.take_batch();
                if let Some(prompt) = &batch.message {
                    chat.fold_sent(prompt, work.outbox);
                }
                if !checkpoints::take_first(chat, batch.clone(), work.jobs) {
                    hand_over(chat, batch);
                }
            }
        } else if chat.problem.is_some() {
            chat.drop_waiting_rewind();
        }
        chat.tell_state(work.outbox);
    }

    fn spent(chat: &Chat, report: UsageReport) -> UsageReport {
        let model = chat.model.as_deref().and_then(krad_domain::ModelId::parse);
        report.or_model(model)
    }

    pub(crate) fn set_acp_title(&mut self, id: &AgentRef, title: &str) -> Option<u64> {
        let chat = self.open.get_mut(id)?;
        chat.harness.acp_agent()?;
        chat.live()?;
        chat.title_seq += 1;
        let request = chat.title_seq;
        chat.live()?.set_acp_title(title.to_owned(), request);
        Some(request)
    }

    pub(crate) fn dismiss_attention(&mut self, target: &AttentionTarget) {
        let id = AgentRef {
            environment: target.environment.clone(),
            terminal: target.terminal,
        };
        if let Some(chat) = self.open.get_mut(&id) {
            chat.dismiss_asks();
        }
    }

    pub(crate) fn ask_waits(&self, id: &AgentRef, ask: ChatAskId) -> bool {
        self.open.get(id).is_some_and(|chat| chat.ask_waits(ask))
    }

    pub(crate) fn remaining_ask_kind(&self, id: &AgentRef) -> Option<AttentionKind> {
        self.open.get(id).and_then(Chat::remaining_ask_kind)
    }

    pub(crate) fn accepts_title(&self, id: &AgentRef, request: u64) -> bool {
        self.open
            .get(id)
            .is_some_and(|chat| chat.title_seq == request)
    }

    pub(crate) fn uses_resume(
        &self,
        environment: &krad_domain::EnvironmentName,
        agent: krad_domain::AcpAgentId,
        resume: &krad_domain::ResumeId,
        except: Option<&AgentRef>,
    ) -> bool {
        self.open.iter().any(|(id, chat)| {
            Some(id) != except
                && &id.environment == environment
                && chat.harness.acp_agent() == Some(agent)
                && chat.resume.as_ref() == Some(resume)
        })
    }
}

fn forked_transcript(chat: &Chat, environments: &Environments) -> Option<PathBuf> {
    let LiveSession::Fork(source) = &chat.session else {
        return None;
    };
    let environment = &chat.id.environment;
    let terminal = environments
        .data(environment)?
        .forked_chat(chat.id.terminal, source)?;
    acp_transcript_file(environment, terminal)
}

fn hand_over(chat: &mut Chat, batch: chat::Batch) {
    let Some(live) = chat.live() else {
        return;
    };
    for command in &batch.commands {
        live.run(command);
    }
    if let Some(prompt) = &batch.message {
        live.send(prompt.clone());
    }
    chat.handed_over(batch);
}
