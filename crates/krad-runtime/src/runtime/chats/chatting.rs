use krad_domain::{
    AcpModeId, AgentPreset, AttentionKind, AttentionTarget, EnvironmentName, Host, ModelOffer,
    NodeEdit, NodeField, Sight, TerminalNode,
};
use krad_protocol::{
    AgentRef, Answer, AttentionCommand, ChatCommand, ErrorCode, EventKind, ModelsCommand, Reply,
    UsageCommand,
};
use std::path::PathBuf;

use crate::chats::{
    ChatCheckpoint, ChatEarlier, ChatEffect, ChatOpening, ChatStart, ChatWork, Chats, FilesIndexed,
    LaunchFacts,
};
use crate::chats::{MentionQuery, UNKNOWN_CHAT};
use crate::environments::{UsageRecord, UNKNOWN_ENVIRONMENT};
use crate::harnesses::opencode::{OpencodeListed, OpencodeStarted};
use crate::input::Input;
use crate::runtime::{refused, AnswerSink, Runtime};
use krad_protocol::{AcpAuthListing, AcpAuthShown};

impl Runtime {
    pub(in crate::runtime) fn with_chat_work<T>(
        &mut self,
        act: impl FnOnce(&mut Chats, &mut ChatWork<'_>) -> T,
    ) -> T {
        let mut effects = Vec::new();
        let mut work = ChatWork {
            jobs: &self.jobs,
            cloud: &mut self.cloud_runs,
            adapters: &mut self.adapters,
            gateway: self.gateway.reached(&self.settings.current.gateway),
            opencode: &mut self.opencode,
            outbox: &mut self.outbox,
            effects: &mut effects,
            usage: &self.usage,
            facts: LaunchFacts {
                settings: &self.settings.current,
                environments: &self.environments,
                hosts: &self.hosts,
                models: &self.models,
                bus: self.bus.as_ref().map(crate::bus::Bus::access),
                usage_budget: self.usage.budget(),
                kraddies: &self.kraddies,
                buffers: &self.buffers,
                secrets: &self.secrets,
                runners: &self.runners,
            },
        };
        let done = act(&mut self.chats, &mut work);
        for effect in effects {
            self.chat_effect(effect);
        }
        done
    }

    pub(in crate::runtime) fn apply_chat_input(&mut self, input: Input) {
        match input {
            Input::Team { id, request, reply } => {
                let _ = reply.send(self.start_team(id, *request));
            }
            Input::Handoff { change, reply } => {
                let key = change.chat.clone();
                let target = change.target;
                let choice = change.choice.clone();
                let result = self.with_chat_work(|chats, work| chats.handoff(*change, work));
                if result == Reply::Accepted {
                    self.environments
                        .keep_handoff(&key, target, choice, &mut self.outbox);
                }
                let _ = reply.send(result);
            }
            Input::OpenChat { chat, start } => self.open_chat(&chat, *start),
            Input::OfferBuffers {
                environment,
                buffers,
            } => self.buffers.offer(environment, buffers),
            Input::Opencode(input) => self.opencode.apply(input, &self.jobs, &mut self.outbox),
            _ => {}
        }
    }

    pub(in crate::runtime) fn open_chat(&mut self, chat: &AgentRef, start: ChatStart) {
        self.with_chat_work(|chats, work| chats.open(chat, start, work));
    }

    pub(in crate::runtime) fn execute_chat(
        &mut self,
        command: ChatCommand,
        sink: AnswerSink,
    ) -> Option<Reply> {
        match command {
            ChatCommand::Open { chat, start } => {
                if let Some(reply) = self.open_refusal(&chat, &start) {
                    return Some(reply);
                }
                self.open_chat(&chat, ChatStart::from(*start));
                Some(Reply::Accepted)
            }
            ChatCommand::Close { chat } => {
                self.chats.close(&chat, &mut self.outbox);
                self.cloud_runs.forget(&chat);
                Some(Reply::Accepted)
            }
            ChatCommand::Page {
                chat,
                before,
                count,
            } => Some(self.answer_chat_page(&chat, (before, count), sink)),
            ChatCommand::Mentions {
                environment,
                root,
                query,
                limit,
            } => Some(self.ask_mentions(&environment, root, MentionQuery { query, limit, sink })),
            ChatCommand::Transcript { environment, ask } => {
                Some(self.ask_transcript(&environment, ask, sink))
            }
            ChatCommand::Subagents { environment, ask } => {
                Some(self.ask_subagents(&environment, ask, sink))
            }
            ChatCommand::History { environment, ask } => {
                Some(self.ask_history(&environment, ask, sink))
            }
            ChatCommand::AcpSessions {
                environment,
                root,
                agent,
            } => Some(self.ask_acp_sessions(&environment, root, agent, sink)),
            ChatCommand::DeleteAcpSession {
                environment,
                root,
                agent,
                session,
            } => Some(self.delete_acp_session(&environment, root, agent, session, sink)),
            ChatCommand::AcpAuthStatus { spot, agent } => {
                Some(self.ask_acp_auth_status(&spot, agent, sink))
            }
            ChatCommand::AcpLogout { spot, agent } => Some(self.logout_acp(&spot, agent, sink)),
            ChatCommand::ForgetMentions => {
                self.chats.mentions.forget();
                Some(Reply::Accepted)
            }
            ChatCommand::AttachImage { chat, image } => Some(self.attach_chat_image(chat, image)),
            ChatCommand::ForgetImages { chat } => Some(self.forget_chat_images(chat)),
            ChatCommand::ForgetTranscript { chat } => {
                self.chats.forget_transcript(&chat);
                Some(Reply::Accepted)
            }
            ChatCommand::ReadImage { image } => Some(self.read_chat_image(image, sink)),
            command => self.with_chat_work(|chats, work| chats.execute(command, work)),
        }
    }

    pub(in crate::runtime) fn flush_chats(&mut self) {
        self.with_chat_work(Chats::flush_all);
    }

    pub(in crate::runtime) fn hear_chats(&mut self) {
        self.with_chat_work(Chats::hear);
    }

    pub(in crate::runtime) fn chat_opened(&mut self, opening: ChatOpening) {
        self.with_chat_work(|chats, work| chats.opened(opening, work));
    }

    pub(in crate::runtime) fn chat_earlier_read(&mut self, earlier: ChatEarlier) {
        self.with_chat_work(|chats, work| chats.earlier_read(earlier, work));
    }

    pub(in crate::runtime) fn chat_checkpoint_taken(&mut self, taken: ChatCheckpoint) {
        self.with_chat_work(|chats, work| chats.checkpoint_taken(taken, work));
    }

    pub(in crate::runtime) fn files_indexed(&mut self, indexed: FilesIndexed) {
        self.chats.mentions.indexed(indexed, self.clock.instant());
    }

    fn answer_chat_page(
        &mut self,
        chat: &AgentRef,
        (before, count): (usize, usize),
        sink: AnswerSink,
    ) -> Reply {
        let Some(page) = self.chats.page(chat, before, count) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        sink.deliver(Answer::ChatPage(page));
        Reply::Accepted
    }

    fn ask_mentions(
        &mut self,
        environment: &EnvironmentName,
        root: PathBuf,
        query: MentionQuery,
    ) -> Reply {
        let Some(host) = self.environments.host_of(environment) else {
            return refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        };
        let link = self.hosts.link(&host);
        self.chats.mentions.ask((link, root), query, &self.jobs);
        Reply::Accepted
    }

    pub(in crate::runtime) fn acp_secrets_read(&mut self, read: crate::chats::AcpSecretsRead) {
        self.with_chat_work(|chats, work| chats.acp_secrets_read(read, work));
    }

    pub(in crate::runtime) fn opencode_started(&mut self, started: OpencodeStarted) {
        let host = started.host.clone();
        let heard = self.opencode.started(started, &mut self.outbox);
        self.read_usage_of_started_opencode(&host);
        let Some(heard) = heard else {
            return;
        };
        self.keep_opencode_models(heard.host.clone(), heard.models);
        self.with_chat_work(|chats, work| chats.opencode_ready(&heard.host, work));
    }

    pub(in crate::runtime) fn opencode_listed(&mut self, listed: OpencodeListed) {
        let Some(host) = self.opencode.listed(&listed, &self.jobs) else {
            return;
        };
        match listed.listed {
            Ok(models) => self.keep_opencode_models(host, models),
            Err(error) => self.outbox.push(EventKind::ModelListFailed {
                host,
                harness: AgentPreset::Opencode,
                error,
            }),
        }
    }

    fn keep_opencode_models(&mut self, host: Host, models: Vec<ModelOffer>) {
        self.chat_effect(ChatEffect::Models {
            host,
            harness: AgentPreset::Opencode,
            models,
        });
    }

    fn reconcile_asks(&mut self, chat: AgentRef) {
        let target = AttentionTarget::new(chat.environment.clone(), chat.terminal);
        if !matches!(
            self.attention.kind_of(&target),
            Some(AttentionKind::Ask | AttentionKind::Permission)
        ) {
            return;
        }
        if self
            .bus
            .as_ref()
            .and_then(|bus| bus.front_ask(&chat))
            .is_some()
        {
            return;
        }
        if let Some(kind) = self.chats.remaining_ask_kind(&chat) {
            self.raise_attention(chat, kind);
        } else {
            let command = AttentionCommand::Dismiss { target };
            self.attention.execute(&command, &mut self.outbox);
        }
    }

    pub(in crate::runtime) fn raise_attention(&mut self, agent: AgentRef, kind: AttentionKind) {
        let title = self.environments.node_title(&agent).unwrap_or_default();
        let command = AttentionCommand::Raise {
            target: AttentionTarget::new(agent.environment, agent.terminal),
            kind,
            sight: Sight::Unwatched,
            title,
        };
        self.attention.execute(&command, &mut self.outbox);
    }

    fn title_chat(&mut self, chat: AgentRef, title: String) {
        let unnamed = self
            .environments
            .data(&chat.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == chat.terminal))
            .is_some_and(TerminalNode::is_unnamed_chat);
        if !unnamed {
            return;
        }
        let edit = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Title(title),
        };
        self.environments
            .edit(chat.environment, &edit.into(), None, &mut self.outbox);
    }

    fn title_acp_chat(&mut self, chat: AgentRef, request: u64, title: String) {
        if !self.chats.accepts_title(&chat, request) {
            return;
        }
        let edit = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Title(title),
        };
        self.environments
            .edit(chat.environment, &edit.into(), None, &mut self.outbox);
    }

    pub(in crate::runtime) fn keep_running_mode(&mut self, chat: AgentRef) {
        if let Some(mode) = self.chats.acp_mode(&chat) {
            self.keep_acp_mode(chat, mode);
        }
    }

    fn keep_acp_mode(&mut self, chat: AgentRef, mode: AcpModeId) {
        let Some(mut choice) = self
            .environments
            .data(&chat.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == chat.terminal))
            .map(|node| node.choice.clone())
        else {
            return;
        };
        let chosen = choice.mode.is_some() || choice.agent_mode.is_some();
        if !chosen || choice.agent_mode.as_ref() == Some(&mode) {
            return;
        }
        choice.mode = mode.permission();
        choice.agent_mode = Some(mode);
        let edit = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Choice(choice),
        };
        self.environments
            .edit(chat.environment, &edit.into(), None, &mut self.outbox);
    }

    fn checkpoint_effect(
        &mut self,
        chat: AgentRef,
        point: krad_domain::RewindPoint,
        checkpoint: krad_domain::GitObjectId,
    ) {
        let Some(mut checkpoints) = self
            .environments
            .data(&chat.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == chat.terminal))
            .map(|node| node.checkpoints.clone())
        else {
            return;
        };
        checkpoints.record(point, checkpoint);
        let edit = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Checkpoints(checkpoints),
        };
        self.environments
            .edit(chat.environment, &edit.into(), None, &mut self.outbox);
    }

    fn chat_effect(&mut self, effect: ChatEffect) {
        let reply = match effect {
            ChatEffect::McpTrust { folder, trust } => {
                self.settings
                    .trust_mcp_project(&folder, trust, &mut self.outbox);
                return;
            }
            ChatEffect::Spent { chat, report } => {
                self.environments.record_usage(
                    chat.environment,
                    &UsageRecord {
                        chat: chat.terminal,
                        report,
                        spending: self.settings.current.spending.clone(),
                    },
                    None,
                    &mut self.outbox,
                );
                return;
            }
            ChatEffect::Checkpointed {
                chat,
                point,
                checkpoint,
            } => {
                self.checkpoint_effect(chat, point, checkpoint);
                return;
            }
            ChatEffect::Titled { chat, title } => {
                self.title_chat(chat, title);
                return;
            }
            ChatEffect::AcpModeRuns { chat, mode } => {
                self.keep_acp_mode(chat, mode);
                return;
            }
            ChatEffect::AcpTitled {
                chat,
                request,
                title,
            } => {
                self.title_acp_chat(chat, request, title);
                return;
            }
            ChatEffect::RaiseAsk { chat, ask, kind } => {
                if self.chats.ask_waits(&chat, ask) {
                    self.raise_attention(chat, kind);
                }
                return;
            }
            ChatEffect::ReconcileAsks { chat } => {
                self.reconcile_asks(chat);
                return;
            }
            ChatEffect::AcpAuth {
                host,
                agent,
                status,
                can_logout,
            } => {
                self.outbox.push(EventKind::AcpAuth(AcpAuthShown {
                    host,
                    agent,
                    auth: AcpAuthListing::Read {
                        status: Some(status),
                        can_logout,
                    },
                }));
                return;
            }
            ChatEffect::Usage {
                host,
                harness,
                news,
            } => {
                let command = UsageCommand::Heard {
                    host,
                    harness,
                    news,
                };
                self.usage.execute(&command, &self.jobs, &mut self.outbox)
            }
            ChatEffect::Models {
                host,
                harness,
                models,
            } => {
                let command = ModelsCommand::Keep {
                    host,
                    harness,
                    models,
                };
                self.models.execute(&command, &mut self.outbox)
            }
        };
        if let Some(Reply::Refused { code, .. }) = reply {
            tracing::debug!(?code, "a chat effect was refused");
        }
    }
}
