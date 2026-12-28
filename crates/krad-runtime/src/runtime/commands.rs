use krad_agents::{AgentKey, Caller, Incoming, Request};
use krad_domain::{AppEvent, Edited, EnvironmentEdit, EnvironmentName, NodeEdit, NodeField};
use krad_protocol::{
    runtime_catalog, AgentRef, Answer, AttentionCommand, BusCommand, Command, ErrorCode, EventKind,
    EventsCommand, HookOrigin, HostCommand, Reply, RequestId, RuntimeCommand, UsageCommand,
};

use super::{refused, AnswerSink, Runtime, NO_BUS, UNSUPPORTED_COMMAND};
use crate::bus::{as_lead, closed_worker_answer, BusNotice};
use crate::environments::UNKNOWN_ENVIRONMENT;
use crate::input::Input;
use crate::repo::git::answer_git;
use crate::runtime::terminals::hooking::{agent_of, hook_report};

impl Runtime {
    pub(super) fn execute(&mut self, id: RequestId, command: Command, sink: AnswerSink) -> Reply {
        match command {
            Command::Target(command) => self.execute_target(command, sink),
            Command::Prompt(command) => self.execute_prompt(command, sink),
            Command::Client(command) => self.execute_client(command),
            Command::Integration(command) => self.execute_integration(command, sink),
            Command::Runtime(RuntimeCommand::Describe) => {
                sink.deliver(Answer::Catalog(Box::new(runtime_catalog())));
                Reply::Accepted
            }
            Command::Runtime(RuntimeCommand::Ping) => {
                self.outbox.push(EventKind::Pong { request: id });
                Reply::Accepted
            }
            Command::Bus(command) => self.execute_bus(command),
            Command::Events(EventsCommand::WatchCodeHosts { watch }) => {
                self.code_hosts.asked = watch.is_on();
                Reply::Accepted
            }
            Command::Events(command) => {
                self.note_finished_agent(&command);
                self.webhooks_edited(&command);
                self.events
                    .execute(&command, &mut self.outbox)
                    .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND))
            }
            Command::Attention(command) => {
                if let AttentionCommand::Dismiss { target } = &command {
                    self.chats.dismiss_attention(target);
                }
                self.attention
                    .execute(&command, &mut self.outbox)
                    .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND))
            }
            Command::Usage(UsageCommand::Place { spot }) => self.place_usage(spot.as_ref()),
            Command::Usage(command) => self
                .usage
                .execute(&command, &self.jobs, &mut self.outbox)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Models(command) => self
                .list_models(&command)
                .or_else(|| self.models.execute(&command, &mut self.outbox))
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Health(command) => self
                .execute_health(command)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Opencode(command) => self
                .execute_opencode(command)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Environments(command) => self
                .execute_environments(command, id)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Session(command) => self.execute_edit(id, command.into()),
            Command::Group(command) => self.execute_edit(id, command.into()),
            Command::Node(command) => self.execute_edit(id, command.into()),
            Command::Host(
                ask @ (HostCommand::SshHosts
                | HostCommand::WslDistros
                | HostCommand::AcpPackages { .. }
                | HostCommand::InstallAcpPackage { .. }),
            ) => self.execute_host_ask(ask, sink),
            Command::Repo(command) => self.execute_repo(command, sink),
            Command::File(command) => self.execute_file(id, command, sink),
            Command::Artifact(command) => self.execute_artifact(command, sink),
            Command::Host(command) => self
                .execute_host(command)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Chat(command) => self
                .execute_chat(command, sink)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Gateway(command) => self
                .gateway
                .execute(command, (&self.jobs, &self.secrets), &mut self.outbox)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Settings(command) => {
                let retention_before = self.settings.current.archive_retention;
                let reply = self.settings.execute(command, &mut self.outbox);
                self.hosts.use_timeouts(self.settings.current.host_timeouts);
                self.runners.webhooks.check_soon();
                self.flush_chats();
                self.run_ready_stops();
                if self.settings.current.archive_retention != retention_before {
                    self.sweep_expired_archives();
                }
                reply.unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND))
            }
            Command::Terminal(command) => self
                .execute_terminal(command)
                .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND)),
            Command::Git(command) => self.execute_git(id, command),
            Command::Changes(command) => self.execute_changes(id, command),
            Command::Agent(command) => self.execute_agent(command),
            Command::Kraddie(command) => self.execute_kraddie(command),
            Command::Variant(command) => self.execute_variant(command),
            Command::Review(command) => self.execute_review(id, command),
            Command::CodeHost(command) => self.execute_code_host(command),
            Command::Runner(command) => self.execute_runner(command),
            Command::Cloud(command) => self.execute_cloud(id, command),
            Command::Runtime(RuntimeCommand::Settle | RuntimeCommand::Unknown)
            | Command::Unknown => refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND),
        }
    }

    fn execute_bus(&mut self, command: BusCommand) -> Reply {
        if let BusCommand::ReplayHook {
            agent,
            report,
            delivered,
        } = command
        {
            self.hear_hook(agent, report, HookOrigin::Replayed { delivered });
            return Reply::Accepted;
        }
        let Some(bus) = &mut self.bus else {
            return refused(ErrorCode::Unsupported, NO_BUS);
        };
        let outbox = &mut self.outbox;
        match command {
            BusCommand::ObserveAgent { agent, seen, hint } => {
                let key = AgentKey::new(agent.environment.as_str(), agent.terminal.as_u64());
                bus.observe(&key, seen, hint);
            }
            BusCommand::ReconcileAgents {
                environments,
                agents,
            } => {
                let environments: Vec<String> = environments
                    .iter()
                    .map(|name| name.as_str().to_owned())
                    .collect();
                bus.reconcile(&environments, agents);
            }
            command => {
                return bus
                    .execute(&command, outbox)
                    .unwrap_or_else(|| refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND));
            }
        }
        Reply::Accepted
    }

    fn execute_edit(
        &mut self,
        id: RequestId,
        (environment, edit): (EnvironmentName, EnvironmentEdit),
    ) -> Reply {
        if edit.is_unknown() {
            self.environments
                .edit(environment, &edit, Some(id), &mut self.outbox);
            return refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND);
        }
        if let EnvironmentEdit::Node(NodeEdit::Open { node, .. }) = &edit {
            if let Some(resume) = &node.resume {
                if let Some(reply) =
                    self.resume_refusal(&environment, Some(node.id), node.harness, resume)
                {
                    return reply;
                }
            }
        }
        if let EnvironmentEdit::Group(krad_domain::GroupEdit::Remove { group }) = &edit {
            let workers: Vec<_> = self
                .environments
                .data(&environment)
                .into_iter()
                .flat_map(|env| &env.nodes)
                .filter(|node| node.group == Some(*group))
                .map(|node| crate::runtime::workers::working::agent(&environment, node.id))
                .collect();
            if workers
                .iter()
                .any(|worker| self.chats.is_busy(worker) || self.workers.is_launching(worker))
            {
                return refused(
                    ErrorCode::Busy,
                    "Stop active agents before removing this project.",
                );
            }
            for worker in workers {
                self.stop_worker(&worker);
            }
        }
        if let EnvironmentEdit::Node(NodeEdit::Close { terminal }) = &edit {
            let node = AgentRef {
                environment: environment.clone(),
                terminal: *terminal,
            };
            self.stop_cloud_node(&node);
            self.workers.closed(&node);
        }
        let title = match &edit {
            EnvironmentEdit::Node(NodeEdit::Set {
                terminal,
                field: NodeField::Title(title),
            }) => Some((*terminal, title.clone())),
            _ => None,
        };
        let edited = self
            .environments
            .edit(environment.clone(), &edit, Some(id), &mut self.outbox);
        if let Some((terminal, title)) = title {
            if edited.as_ref().is_some_and(Edited::applied) {
                let chat = AgentRef {
                    environment: environment.clone(),
                    terminal,
                };
                self.chats.set_acp_title(&chat, &title);
            }
        }
        if let EnvironmentEdit::Node(NodeEdit::Set {
            terminal,
            field: NodeField::Choice(_),
        }) = &edit
        {
            self.keep_running_mode(AgentRef {
                environment: environment.clone(),
                terminal: *terminal,
            });
        }
        match edited {
            Some(Edited::Deleted(chats)) => {
                self.forget_archived(environment, chats);
                Reply::Accepted
            }
            Some(_) => Reply::Accepted,
            None => refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT),
        }
    }

    fn note_finished_agent(&mut self, command: &EventsCommand) {
        if let EventsCommand::Publish {
            environment,
            group: Some(group),
            event: AppEvent::AgentFinished { .. },
            ..
        } = command
        {
            self.git.sweep.note_finished(environment, *group);
        }
    }

    pub(super) fn answer_bus(&mut self, incoming: Incoming) {
        if self.bus.is_none() {
            tracing::debug!("a bus request reached a runtime without a bus");
            return;
        }
        if let Some(incoming) = self.hold_for_models(incoming) {
            self.answer_ready(incoming);
        }
    }

    pub(super) fn answer_ready(&mut self, incoming: Incoming) {
        let Incoming {
            from,
            request,
            reply,
        } = incoming;
        if let Caller::Git(_) = &from {
            answer_git(request, reply, self.hosts.prompts());
            return;
        }
        if let (Caller::Terminal(terminal), Request::Hook { .. }) = (&from, &request) {
            let agent = agent_of(terminal);
            if let Some(report) = hook_report(request) {
                let answer = self.hear_hook(agent, report, HookOrigin::Live);
                if reply.send(answer).is_err() {
                    tracing::trace!("a hook left before its answer");
                }
            }
            return;
        }
        let Some((from, request, reply)) = self.answer_elsewhere(from, request, reply) else {
            return;
        };
        let Some((from, request, reply)) = self.answer_move_proposals(from, request, reply) else {
            return;
        };
        let data = match &from {
            Caller::Terminal(terminal) => self
                .environments
                .data(&EnvironmentName::new(terminal.environment.clone())),
            Caller::Lead(_) | Caller::Git(_) | Caller::Client => None,
        };
        let from = as_lead(from, &request, data);
        if let Some(answer) = closed_worker_answer(&from, &request, data) {
            if reply.send(answer).is_err() {
                tracing::trace!("a bus caller left before its answer");
            }
            return;
        }
        let incoming = Incoming {
            from,
            request,
            reply,
        };
        let Some(incoming) = self
            .list_all(incoming)
            .and_then(|incoming| self.answer_target_requests(incoming))
            .and_then(|incoming| self.answer_prompt_requests(incoming))
            .and_then(|incoming| self.answer_app_commands(incoming))
            .and_then(|incoming| self.answer_kraddie_requests(incoming))
            .and_then(|incoming| self.answer_artifact_requests(incoming))
            .and_then(|incoming| self.answer_git_requests(incoming))
            .and_then(|incoming| self.answer_variant_requests(incoming))
            .and_then(|incoming| self.answer_session_asks(incoming))
            .and_then(|incoming| self.answer_waits(incoming))
            .and_then(|incoming| self.answer_for_leads(incoming))
            .and_then(|incoming| self.answer_on_chats(incoming))
            .and_then(|incoming| self.answer_on_terminals(incoming))
            .and_then(|incoming| self.answer_unreached(incoming))
        else {
            return;
        };
        let notice = self
            .bus
            .as_mut()
            .and_then(|bus| bus.answer(incoming, &mut self.outbox));
        match notice {
            Some(BusNotice::Ask(pending)) => {
                self.raise_agent_attention(&pending.agent, pending.kind.attention());
            }
            Some(BusNotice::Status(report)) => {
                let host = self
                    .environments
                    .host_of(&report.agent.environment)
                    .unwrap_or_default();
                self.usage.execute(
                    &UsageCommand::Statusline {
                        host,
                        status: report.status,
                    },
                    &self.jobs,
                    &mut self.outbox,
                );
            }
            None => {}
        }
    }

    pub(super) fn apply_bus(&mut self, input: Input) {
        let Some(bus) = &mut self.bus else {
            return;
        };
        match input {
            Input::BusRespond {
                delegation,
                response,
            } => bus.respond(delegation, response),
            Input::BusDropped(delegation) => bus.dropped(delegation),
            Input::Delegate(delegate) => bus.delegate_to(delegate),
            Input::Command { .. }
            | Input::Subscribe { .. }
            | Input::Snapshot { .. }
            | Input::Settings(_)
            | Input::Bus(_)
            | Input::WebhookTested(_)
            | Input::JobDone(_)
            | Input::SettingsNotSaved(_)
            | Input::LayoutNotSaved(_)
            | Input::KraddieNotSaved(_)
            | Input::DigestHeard { .. }
            | Input::OpenTerminal { .. }
            | Input::TerminalAction { .. }
            | Input::WatchTerminal { .. }
            | Input::UnwatchTerminal { .. }
            | Input::TerminalPalette(_)
            | Input::Runner(_)
            | Input::MachineChannel { .. }
            | Input::ArchiveChange { .. }
            | Input::Team { .. }
            | Input::Handoff { .. }
            | Input::OpenChat { .. }
            | Input::OfferBuffers { .. }
            | Input::Opencode(_)
            | Input::Wake
            | Input::Tick
            | Input::Stop => {}
        }
    }
}
