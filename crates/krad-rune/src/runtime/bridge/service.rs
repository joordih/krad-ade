use super::{
    artifacts, cloud, composer, earlier, extensions, files, images, kraddies, marks, notices,
    question, settings, sign_in, variants, workspace, Request, Update, BUSY_PACE, IDLE_PACE,
};
use crate::{
    features::session::terminal, features::variants::run as run_variant,
    runtime::chat::commands as chat_commands, runtime::chat::feed as chat_feed, runtime::connect,
    runtime::connection,
};
use krad_protocol::{AgentRef, ChatCommand};
use krad_runtime::Delegated;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};

pub(super) fn run(input: &Receiver<Request>, emit: impl Fn(Update) + Sync) -> Result<(), String> {
    let Some(connection) = connection::connect()? else {
        return Err("Profile in use · Read only".into());
    };
    serve_connected(&connection, input, emit)
}

pub(super) fn serve_connected(
    connection: &connection::Connection,
    input: &Receiver<Request>,
    emit: impl Fn(Update) + Sync,
) -> Result<(), String> {
    let client = &connection.client;
    emit(Update::ProfileDir(connection.dir.clone()));
    let connect = connect::Host::start(client, &connection.dir);
    serve_with(
        client,
        Some(connect),
        Some(&connection.tool_asks),
        input,
        emit,
    )
}

#[cfg(test)]
pub(super) fn serve(
    client: &krad_client::InProcess,
    input: &Receiver<Request>,
    emit: impl Fn(Update) + Sync,
) -> Result<(), String> {
    serve_with(client, None, None, input, emit)
}

fn serve_with(
    client: &krad_client::InProcess,
    connect: Option<connect::Host>,
    tool_asks: Option<&Receiver<Delegated>>,
    input: &Receiver<Request>,
    emit: impl Fn(Update) + Sync,
) -> Result<(), String> {
    terminal::detect_profiles();
    let emit = &emit;
    let (queries, requests) = channel();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            composer::follow(client, &requests, |catalog| {
                emit(Update::Composer(Box::new(catalog)));
            });
        });
        let served = dispatch(&queries, client, (connect, tool_asks), input, emit);
        drop(queries);
        served
    })
}

pub(super) fn lookup<'a>(
    environments: &'a [krad_domain::EnvironmentData],
    key: &AgentRef,
) -> Result<&'a krad_domain::EnvironmentData, String> {
    environments
        .iter()
        .find(|env| env.name == key.environment)
        .ok_or_else(|| "Workspace unavailable".to_owned())
}

fn open_chat(
    client: &krad_client::InProcess,
    environments: &[krad_domain::EnvironmentData],
    key: AgentRef,
    emit: &impl Fn(Update),
) -> Option<(AgentRef, chat_feed::Watch)> {
    match lookup(environments, &key).and_then(|env| chat_commands::open(client, env, key.terminal))
    {
        Ok(()) => Some((key.clone(), chat_feed::watch(client, key))),
        Err(error) => {
            emit(Update::Failed(key, error));
            None
        }
    }
}

fn poll_chat(
    client: &krad_client::InProcess,
    watch: &mut Option<(AgentRef, chat_feed::Watch)>,
    emit: &impl Fn(Update),
) {
    if let Some((key, stream)) = watch {
        if let Some((end, result)) = stream.sought() {
            emit(Update::Page(key.clone(), end, result));
        }
        match stream.poll(client) {
            Ok(Some(summary)) => emit(Update::Chat(Box::new(summary))),
            Ok(None) => {}
            Err(error) => {
                emit(Update::Failed(key.clone(), error));
                *watch = None;
            }
        }
    }
}

fn handoff(
    client: &krad_client::InProcess,
    env: &mut [krad_domain::EnvironmentData],
    change: krad_runtime::ChatHandoff,
) -> Update {
    let chat = change.chat.clone();
    Update::Delivered(chat, chat_commands::handoff(client, env, change))
}

fn send_chat(
    client: &krad_client::InProcess,
    environments: &[krad_domain::EnvironmentData],
    key: AgentRef,
    text: &str,
) -> Update {
    let result = submit_text(client, environments, &key, text);
    Update::Delivered(key, result)
}

fn tell_chat(
    client: &krad_client::InProcess,
    environments: &[krad_domain::EnvironmentData],
    key: AgentRef,
    super::chat::subagents::Said { text, images }: super::chat::subagents::Said,
) -> Update {
    let result = if images.is_empty() {
        submit_text(client, environments, &key, &text)
    } else {
        images::send(client, environments, key.clone(), &text, images)
    };
    Update::Told(key, result)
}

fn submit_text(
    client: &krad_client::InProcess,
    environments: &[krad_domain::EnvironmentData],
    key: &AgentRef,
    text: &str,
) -> Result<(), String> {
    lookup(environments, key).and_then(|env| {
        chat_commands::send(
            client,
            env,
            key.terminal,
            text,
            chat_commands::Conversation::Existing,
        )
    })
}

fn configure_chat(
    client: &krad_client::InProcess,
    environments: &mut [krad_domain::EnvironmentData],
    (watch, neighbors): (
        &mut Option<(AgentRef, chat_feed::Watch)>,
        &mut super::neighbors::Observers,
    ),
    key: AgentRef,
    command: ChatCommand,
) -> Update {
    let earlier = matches!(command, ChatCommand::ShowEarlier { .. });
    let result = chat_commands::configure(client, environments, command);
    if earlier && result.is_ok() {
        if let Some((_, stream)) = watch.as_mut().filter(|(active, _)| *active == key) {
            stream.more();
        } else if let Some(stream) = neighbors.watch(&key) {
            stream.more();
        }
    }
    Update::CommandFinished(key, result)
}

struct WorkspaceWatch<'a> {
    tool_asks: Option<&'a Receiver<Delegated>>,
    inbox: crate::runtime::attention_feed::Watch,
    marks: marks::Watch,
    sessions: workspace::sessions::Watch,
    checkout: workspace::worktree::Pending,
    cloud: cloud::Pending,
    transfer: cloud::transfer::Pending,
}

impl<'a> WorkspaceWatch<'a> {
    fn publish(&mut self, client: &krad_client::InProcess, job: cloud::Job) {
        self.cloud.start(client, job, self.transfer.busy());
    }
    fn transfer(&mut self, client: &krad_client::InProcess, job: cloud::transfer::Job) {
        self.transfer.start(client, job, self.cloud.busy());
    }

    fn new(
        client: &krad_client::InProcess,
        environments: &[krad_domain::EnvironmentData],
        tool_asks: Option<&'a Receiver<Delegated>>,
    ) -> Self {
        Self {
            tool_asks,
            inbox: crate::runtime::attention_feed::watch(client),
            marks: marks::Watch::initial(environments),
            sessions: workspace::sessions::Watch::initial(environments),
            checkout: workspace::worktree::Pending::default(),
            cloud: cloud::Pending::default(),
            transfer: cloud::transfer::Pending::default(),
        }
    }

    fn poll(
        &mut self,
        client: &krad_client::InProcess,
        environments: &mut Vec<krad_domain::EnvironmentData>,
        emit: &impl Fn(Update),
    ) -> Result<(), String> {
        if let Some(items) = self.inbox.poll_with(|feed| {
            sign_in::observe(feed, emit);
            question::observe(feed, emit);
            artifacts::observe(feed, emit);
            extensions::observe(feed, emit);
            self.checkout.observe(feed);
            self.cloud.observe(feed);
            self.transfer.observe(feed);
            self.marks.observe(feed, environments, emit);
            self.sessions.observe(feed, environments);
        })? {
            emit(Update::Inbox(notices::Inbox::from_watch(
                items,
                &self.inbox,
            )));
        }
        extensions::forward(self.tool_asks, emit);
        self.sessions.poll(client, environments, emit);
        self.cloud.poll(client, environments);
        self.transfer.poll(client, environments);
        self.checkout.poll(client, environments);
        Ok(())
    }
}

impl WorkspaceWatch<'_> {
    fn select(
        &mut self,
        client: &krad_client::InProcess,
        chat: Option<AgentRef>,
        environments: &mut Vec<krad_domain::EnvironmentData>,
        emit: &impl Fn(Update),
    ) -> Option<(AgentRef, chat_feed::Watch)> {
        let chat = chat?;
        self.sessions.expect(&chat, environments);
        self.sessions.poll(client, environments, emit);
        open_chat(client, environments, chat, emit)
    }
}

fn interrupt_chat(client: &krad_client::InProcess, key: AgentRef) -> Update {
    let result = chat_commands::submit(client, ChatCommand::Interrupt { chat: key.clone() });
    Update::CommandFinished(key, result)
}

fn dispatch(
    queries: &std::sync::mpsc::Sender<composer::usage::ChatSpend>,
    client: &krad_client::InProcess,
    (connect, tool_asks): (Option<connect::Host>, Option<&Receiver<Delegated>>),
    input: &Receiver<Request>,
    emit: impl Fn(Update),
) -> Result<(), String> {
    let mut environments = workspace::snapshot(client)?;
    let mut workspace_watch = WorkspaceWatch::new(client, &environments, tool_asks);
    let watch_companions = || crate::features::kraddies::adapter::watch(client);
    let mut companions = crate::COMPANIONS_ENABLED.then(watch_companions);
    let mut variants = crate::features::variants::watch(client);
    let mut settings = settings::Settings::with_connect(connect);
    let mut reviews = Vec::new();
    let mut shells = Vec::new();
    emit(Update::Connected);
    let mut images = images::Watch::start(client);
    let mut neighbors = super::neighbors::Observers::default();
    let mut watch: Option<(AgentRef, chat_feed::Watch)> = None;
    loop {
        let busy = watch.is_some() || !shells.is_empty();
        match input.recv_timeout(if busy { BUSY_PACE } else { IDLE_PACE }) {
            Ok(Request::Connect(command)) => composer::connect(client, command),
            Ok(Request::SignIn(id, value)) => sign_in::submit(client, id, value),
            Ok(Request::Question(command)) => question::submit(client, command),
            Ok(Request::VariantTasks(query)) => variants.tasks(client, query),
            Ok(Request::Variant(request)) => emit(Update::Variant(run_variant(client, request))),
            Ok(Request::Worktree(target)) => {
                let opened = variants::open(client, target, &mut environments);
                emit(Update::Worktree(Box::new(opened)));
            }
            Ok(Request::Kraddie(action)) => {
                companions.get_or_insert_with(watch_companions);
                if let Some(change) = kraddies::run(client, *action, &mut environments) {
                    emit(Update::Kraddie(Box::new(change)));
                }
            }
            Ok(Request::Settings(action)) => settings.dispatch(client, action, &emit),
            Ok(Request::Review(job)) => reviews.extend(job.start(client)),
            Ok(Request::Terminal(query)) => shells.extend(terminal::start::start(client, query)),
            Ok(Request::Search(job)) => job.start(client),
            Ok(Request::Ask(ask)) => ask.start(client),
            Ok(Request::RefreshGit(command)) => workspace::refresh(client, command),
            Ok(Request::ChatSpend(job)) => drop(queries.send(job)),
            Ok(Request::Spend(reply)) => composer::usage::read_spend(client, reply),
            Ok(Request::Usage(command)) => composer::usage::send(client, command),
            Ok(Request::Seen(target)) => notices::seen(client, target),
            Ok(Request::Observe(key, visible)) => neighbors.observe(client, key, visible),
            Ok(Request::Select(next)) => {
                watch = workspace_watch.select(client, next, &mut environments, &emit);
            }
            Ok(request @ (Request::Seek(..) | Request::Window(..))) => {
                earlier::read(client, &mut watch, &mut neighbors, request);
            }
            Ok(Request::Appearance(command)) => emit(settings::appearance(client, command)),
            Ok(Request::Mark(job)) => job.run(client),
            Ok(Request::Panes(job)) => job.run(client, &mut environments),
            Ok(Request::Scale(job)) => job.run(client, &mut environments),
            Ok(Request::Rename(job)) => job.run(client, &mut environments),
            Ok(Request::RemoveProject(job)) => job.run(client, &mut environments),
            Ok(Request::CloseWorkspace(job)) => job.run(client, &mut environments),
            Ok(Request::Archive(job)) => job.run(client, &mut environments),
            Ok(Request::CloseShell(job)) => job.run(client, &mut environments),
            Ok(Request::Cloud(job)) => workspace_watch.publish(client, *job),
            Ok(Request::Transfer(job)) => workspace_watch.transfer(client, *job),
            Ok(Request::Checkout(job)) => workspace_watch.checkout.start(client, *job),
            Ok(Request::OpenFolder(job)) => job.run(client, &mut environments),
            Ok(Request::NewMachine(job)) => job.run(client, &mut environments),
            Ok(Request::Activation(job)) => job.run(client, &mut environments),
            Ok(Request::Toolchain(job)) => job.run(client),
            Ok(Request::Prepare(job)) => job.start(client.clone()),
            Ok(Request::Create(job)) => job.run(client, &mut environments),
            Ok(Request::ProjectFiles(job)) => job.run(client, &environments),
            Ok(Request::Extension(job)) => job.run(client, &environments),
            Ok(Request::Save(job)) => files::save(client, &environments, *job),
            Ok(Request::Configure(key, command)) => emit(configure_chat(
                client,
                &mut environments,
                (&mut watch, &mut neighbors),
                key,
                *command,
            )),
            Ok(Request::Interrupt(key)) => emit(interrupt_chat(client, key)),
            Ok(Request::Answer(key, ask, command)) => {
                let result = chat_commands::submit(client, *command);
                emit(Update::Answered(key, ask, result));
            }
            Ok(Request::Handoff(change)) => emit(handoff(client, &mut environments, *change)),
            Ok(Request::Send(key, text)) => emit(send_chat(client, &environments, key, &text)),
            Ok(Request::Tell(key, said)) => emit(tell_chat(client, &environments, key, said)),
            Ok(Request::Images(job)) => job.run(client, &environments, &emit),
            Ok(Request::Models(spot, key)) => list_models(client, spot, key, &emit),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let updates = variants.poll()?.into_iter();
        updates.map(Update::Variant).for_each(&emit);
        poll_companions(companions.as_mut(), &emit)?;
        let updates = settings.poll()?.into_iter();
        updates.map(Update::Settings).for_each(&emit);
        reviews.retain_mut(|pending| !pending.done());
        shells.retain_mut(|watch| !watch.done(client));
        images.poll()?.into_iter().for_each(&emit);
        workspace_watch.poll(client, &mut environments, &emit)?;
        poll_chat(client, &mut watch, &emit);
        neighbors.poll(client, &emit);
    }
}

fn poll_companions(
    companions: Option<&mut crate::features::kraddies::adapter::Watch>,
    emit: &impl Fn(Update),
) -> Result<(), String> {
    if let Some(watch) = companions {
        for update in watch.poll()? {
            emit(Update::Kraddie(Box::new(kraddies::Change::State(update))));
        }
    }
    Ok(())
}

fn list_models(
    client: &krad_client::InProcess,
    spot: krad_protocol::HarnessSpot,
    key: composer::Key,
    emit: &impl Fn(Update),
) {
    if let Err(error) = composer::list(client, spot, key.1) {
        emit(Update::ModelsRefused(key, error));
    }
}
