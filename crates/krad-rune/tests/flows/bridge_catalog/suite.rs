use super::team::{ANSWER_WANTED, WORKING};
use super::*;
use crate::features::chat::{WorkerKind, WorkerTarget};
use crate::runtime::chat::feed::SharedPage;
use krad_domain::{
    AskKind, ContextSize, EnvironmentName, SessionLead, SessionSpec, TerminalId, ToolKind, Worker,
};
use krad_protocol::{ChatAsk, ModelsOrigin};
use std::path::PathBuf;

const ENV: &str = "main";
const LEAD: TerminalId = TerminalId(1);
const BUSY: TerminalId = TerminalId(2);
const ASKING: TerminalId = TerminalId(3);
const CLOSED: TerminalId = TerminalId(4);

fn key(terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENV.to_owned()),
        terminal,
    }
}

fn worker(terminal: TerminalId, task: &str, open: bool) -> Worker {
    Worker {
        terminal,
        task: task.to_owned(),
        session: open.then_some(krad_domain::SessionId(9)),
        reopen: None,
        reports_to: None,
        led_by: None,
        spent: krad_domain::Spend::default(),
    }
}

fn environment() -> EnvironmentData {
    let mut env = EnvironmentData::empty(EnvironmentName::new(ENV.to_owned()));
    let session = env.new_session(None, SessionSpec::default());
    if let Some(session) = env.sessions.iter_mut().find(|s| s.id == session) {
        let mut lead = SessionLead::new(AgentPreset::ClaudeCode, None);
        lead.terminal = Some(LEAD);
        lead.workers = vec![
            worker(BUSY, "Port the theme tokens\nand tests", true),
            worker(ASKING, "Wire the bus", true),
            worker(CLOSED, "Old task", false),
        ];
        session.lead = Some(lead);
    }
    env
}

fn state(harness: AgentPreset, working: bool) -> Box<ChatState> {
    let mut state = ChatState::new(harness);
    state.alive = true;
    state.working = working;
    Box::new(state)
}

fn offer(value: &str, name: &str, source: Option<ModelSource>) -> ModelOffer {
    ModelOffer {
        value: value.to_owned(),
        name: name.to_owned(),
        source,
        context: Some(ContextSize::OneMillion),
        ..ModelOffer::default()
    }
}

fn listed(harness: AgentPreset, models: Vec<ModelOffer>) -> EventKind {
    EventKind::ModelsListed {
        listed: ListedModels {
            host: Host::Local,
            harness,
            models,
        },
        origin: ModelsOrigin::Listing,
    }
}

fn summary(harness: AgentPreset) -> SharedChat {
    SharedChat {
        state: *state(harness, false),
        tail: SharedPage {
            chat: key(LEAD),
            len: 0,
            from: 0,
            messages: crate::runtime::chat::feed::Messages::default(),
        },
        asks: Vec::new(),
    }
}

fn fold() -> Fold {
    let mut fold = Fold::default();
    fold.event(EventKind::EnvironmentOpened {
        environment: Box::new(environment()),
    });
    fold.event(EventKind::ChatOpened {
        chat: key(BUSY),
        state: state(AgentPreset::Codex, true),
    });
    fold.event(EventKind::ChatOpened {
        chat: key(ASKING),
        state: state(AgentPreset::ClaudeCode, false),
    });
    fold.event(EventKind::ChatAsk(ChatAsk {
        chat: key(ASKING),
        ask: ChatAskId(5),
        kind: AskKind::Permission {
            tool: "Bash".into(),
            kind: ToolKind::Read,
            summary: "cargo test".into(),
            title: None,
            edit: None,
        },
        can_allow_always: false,
    }));
    fold
}

#[test]
fn a_lead_shows_its_open_workers_from_the_runtime_and_nothing_else() {
    let mut fold = fold();
    let mut shown = Shown::default();
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    let rows: Vec<_> = shown
        .workers
        .iter()
        .map(|w| (w.name.as_str(), w.status.as_str(), w.kind))
        .collect();
    assert_eq!(
        rows,
        [
            ("Port the theme tokens", WORKING, WorkerKind::Running),
            ("Wire the bus", ANSWER_WANTED, WorkerKind::Waiting),
        ]
    );
    assert_eq!(shown.workers[0].harness, AgentPreset::Codex.display_name());
    assert_eq!(
        shown.workers[1].target,
        WorkerTarget {
            session: krad_domain::SessionId(9),
            chat: key(ASKING),
        }
    );
    fold.event(EventKind::ChatAskSettled {
        chat: key(ASKING),
        ask: ChatAskId(5),
    });
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    assert_eq!(shown.workers[1].kind, WorkerKind::Done);
    let closed = &shown.subagents[2];
    assert_eq!(closed.name, "Old task");
    assert_eq!(closed.status, "Closed");
    assert!(closed.session.is_none() && closed.open().is_none());
    assert!(shown.subagents[0].since.is_some() && shown.subagents[0].until.is_none());
    let mut answer = krad_domain::ChatMessage::new(
        krad_domain::Speaker::Assistant,
        "\nTokens ported.\nAll tests pass.".into(),
    );
    answer.running = true;
    let heard = |message: &krad_domain::ChatMessage| EventKind::ChatMessageChanged {
        chat: key(BUSY),
        index: 1,
        message: Box::new(message.clone()),
    };
    fold.event(heard(&answer));
    assert_eq!(fold.catalog().subagents[&key(LEAD)][0].line, "");
    answer.running = false;
    fold.event(heard(&answer));
    fold.event(EventKind::ChatState {
        chat: key(BUSY),
        state: state(AgentPreset::Codex, false),
    });
    let finished = &fold.catalog().subagents[&key(LEAD)][0];
    assert_eq!(finished.line, "Tokens ported.");
    assert!(finished.until.is_some());
}

#[test]
fn a_worker_whose_chat_is_not_open_offers_its_saved_history() {
    let mut env = environment();
    let mut node: krad_domain::TerminalNode = serde_json::from_str(
        r#"{"id":2,"title":"Worker","kind":"Chat","state":"Idle","harness":"Codex","resume":"worker-run"}"#,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));
    let mut fold = Fold::default();
    env.nodes.push(node.clone());
    fold.event(EventKind::EnvironmentOpened {
        environment: Box::new(env.clone()),
    });
    let shown = |fold: &Fold| fold.catalog().subagents[&key(LEAD)][0].clone();
    let resting = shown(&fold);
    assert!(!resting.is_live);
    let history = resting.history.map(|ask| (ask.harness, ask.resume));
    assert_eq!(
        history,
        node.resume.take().map(|id| (AgentPreset::Codex, id))
    );
    fold.event(EventKind::ChatOpened {
        chat: key(BUSY),
        state: state(AgentPreset::Codex, false),
    });
    let opened = shown(&fold);
    assert!(opened.is_live && opened.history.is_none());
}

#[test]
fn a_subagent_in_another_environment_shows_with_its_place_and_its_own_state() {
    const SERVER: &str = "server";
    let place = EnvironmentName::new(SERVER.to_owned());
    let mut home = environment();
    let mut server = EnvironmentData::empty(place.clone());
    let session = server.new_session(None, SessionSpec::default());
    if let Some(found) = server.sessions.iter_mut().find(|found| found.id == session) {
        found.tabs.add_terminal(BUSY);
    }
    let away = |environment: &str| krad_domain::AwayWorker {
        environment: EnvironmentName::new(environment.to_owned()),
        terminal: BUSY,
        task: "Run the migration".to_owned(),
        owes_report: true,
        led_by: None,
    };
    for session in &mut home.sessions {
        if let Some(lead) = &mut session.lead {
            lead.away = vec![away(SERVER), away("forgotten")];
        }
    }
    let mut fold = Fold::default();
    for environment in [home, server] {
        fold.event(EventKind::EnvironmentOpened {
            environment: Box::new(environment),
        });
    }
    let there = AgentRef {
        environment: place,
        terminal: BUSY,
    };
    fold.event(EventKind::ChatOpened {
        chat: there.clone(),
        state: state(AgentPreset::Codex, true),
    });
    let catalog = fold.catalog();
    let shown = &catalog.subagents[&key(LEAD)];
    assert_eq!(shown.len(), 4);
    assert_eq!(shown[3].chat, there);
    assert_eq!(shown[3].name, "Run the migration");
    assert_eq!(shown[3].place.as_deref(), Some(SERVER));
    assert_eq!(shown[3].status, WORKING);
    assert_eq!(shown[3].session, Some(session));
    assert!(shown[0].place.is_none());
    assert!(catalog.worker_sessions[SERVER].contains(&session));
}

#[test]
fn models_come_from_the_listing_of_the_chats_host_and_harness() {
    let mut fold = fold();
    fold.event(listed(
        AgentPreset::ClaudeCode,
        vec![
            offer(
                "opus",
                "Claude Opus",
                Some(ModelSource::Provider("anthropic".into())),
            ),
            offer("not a valid id", "Broken", None),
        ],
    ));
    fold.event(listed(
        AgentPreset::Codex,
        vec![offer("gpt-5", "GPT-5", None)],
    ));
    let mut shown = Shown::default();
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    assert_eq!(shown.models.len(), 1);
    assert_eq!(shown.models[0].name, "Claude Opus");
    assert_eq!(shown.models[0].provider, "anthropic");
    assert_eq!(shown.models[0].id.as_str(), "opus");
    assert_eq!(shown.models[0].context, ContextSize::OneMillion.label());

    fold.event(listed(
        AgentPreset::ClaudeCode,
        vec![offer("sonnet", "Claude Sonnet", Some(ModelSource::Free))],
    ));
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    assert_eq!(shown.models.len(), 1);
    assert_eq!(shown.models[0].provider, FREE);
    shown.show(None);
    assert_eq!(shown.models, []);
    shown.show(Some(&summary(AgentPreset::Codex)));
    assert_eq!(shown.models.len(), 1);
    assert_eq!(shown.models[0].id.as_str(), "gpt-5");
    shown.show(Some(&summary(AgentPreset::ClaudeCode)));
    assert_eq!(shown.models[0].id.as_str(), "sonnet");
}

#[test]
fn without_runtime_data_the_composer_stays_empty() {
    let mut shown = Shown::default();
    shown.replace(
        Fold::default().catalog(),
        Some(&summary(AgentPreset::ClaudeCode)),
    );
    assert_eq!(shown.models, []);
    assert_eq!(shown.workers, []);
    shown.replace(fold().catalog(), None);
    assert_eq!(shown.models, []);
    assert_eq!(shown.workers, []);
}

#[test]
fn a_closed_environment_drops_its_workers() {
    let mut fold = fold();
    fold.event(EventKind::EnvironmentClosed {
        environment: EnvironmentName::new(ENV.to_owned()),
    });
    assert_eq!(fold.catalog(), Catalog::default());
}

const PROJECT: &str = "/work/krad";

fn group_git(branch: &str) -> GroupGit {
    GroupGit {
        repo_root: PathBuf::from(PROJECT),
        status: krad_domain::GitStatus {
            branch: Some(branch.to_owned()),
            ..krad_domain::GitStatus::default()
        },
        lines: HashMap::new(),
        worktrees: Vec::new(),
        refs: krad_domain::Refs::default(),
    }
}

fn git_read(host: Host, root: &str, git: Option<GroupGit>) -> EventKind {
    EventKind::GitRead(krad_protocol::GitRead {
        host,
        root: PathBuf::from(root),
        git: git.map(Box::new),
    })
}

fn project_fold() -> Fold {
    let mut env = environment();
    env.add_group(PathBuf::from(PROJECT), None);
    let mut fold = Fold::default();
    fold.event(EventKind::EnvironmentOpened {
        environment: Box::new(env),
    });
    fold
}

fn bridge(fold: &Fold) -> crate::runtime::bridge::Bridge {
    let mut bridge = crate::runtime::bridge::Bridge::default();
    bridge.composer.replace(fold.catalog(), None);
    bridge
}

fn remote() -> Host {
    Host::Extension {
        machine: krad_domain::ExtensionMachine {
            extension: "box".into(),
            kind: "vm".into(),
            id: "1".into(),
            label: "Box".into(),
        },
    }
}

#[test]
fn a_project_git_read_is_found_by_the_exact_host_and_root() {
    let mut fold = project_fold();
    fold.event(git_read(remote(), PROJECT, Some(group_git("remote"))));
    fold.event(git_read(Host::Local, "/work", Some(group_git("parent"))));
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("main"))));
    let bridge = bridge(&fold);
    let read = bridge.project_git(ENV, Path::new(PROJECT));
    assert_eq!(
        read.and_then(|git| git.status.branch.as_deref()),
        Some("main")
    );
    assert!(bridge.project_git(ENV, Path::new("/work")).is_none());
    assert!(bridge.project_git("other", Path::new(PROJECT)).is_none());
}

#[test]
fn a_project_read_survives_other_events_without_a_copy() {
    let mut fold = project_fold();
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("main"))));
    let first = fold.catalog();
    fold.event(listed(AgentPreset::Codex, Vec::new()));
    let second = fold.catalog();
    let kept = |catalog: &Catalog| catalog.git.at(&Host::Local, Path::new(PROJECT)).cloned();
    assert!(matches!(
        (kept(&first), kept(&second)),
        (Some(a), Some(b)) if Arc::ptr_eq(&a, &b)
    ));
}

#[test]
fn stale_project_reads_are_dropped() {
    let mut fold = project_fold();
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("main"))));
    fold.event(git_read(Host::Local, PROJECT, None));
    assert!(bridge(&fold).project_git(ENV, Path::new(PROJECT)).is_none());
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("main"))));
    fold.event(EventKind::EnvironmentClosed {
        environment: EnvironmentName::new(ENV.to_owned()),
    });
    assert_eq!(fold.catalog().git, git::Reads::default());
    let mut env = environment();
    env.add_group(PathBuf::from(PROJECT), None);
    let reopen = || EventKind::EnvironmentOpened {
        environment: Box::new(env.clone()),
    };
    fold.event(reopen());
    assert!(bridge(&fold).project_git(ENV, Path::new(PROJECT)).is_none());
    fold.event(EventKind::EnvironmentClosed {
        environment: EnvironmentName::new(ENV.to_owned()),
    });
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("late"))));
    fold.event(reopen());
    assert!(bridge(&fold).project_git(ENV, Path::new(PROJECT)).is_none());
}

#[test]
fn closing_one_workspace_preserves_another_workspaces_shared_project() {
    let mut fold = project_fold();
    let mut shared = EnvironmentData::empty(EnvironmentName::new("shared".into()));
    shared.add_group(PathBuf::from(PROJECT), None);
    fold.event(EventKind::EnvironmentOpened {
        environment: Box::new(shared),
    });
    fold.event(git_read(Host::Local, PROJECT, Some(group_git("main"))));
    fold.event(EventKind::EnvironmentClosed {
        environment: EnvironmentName::new(ENV.to_owned()),
    });
    let bridge = bridge(&fold);
    assert!(bridge.project_git(ENV, Path::new(PROJECT)).is_none());
    assert_eq!(
        bridge
            .project_git("shared", Path::new(PROJECT))
            .and_then(|git| git.status.branch.as_deref()),
        Some("main")
    );
}

fn found_here(agents: Vec<AgentPreset>) -> EventKind {
    EventKind::LocalAgentsFound(krad_protocol::LocalAgents {
        place: krad_protocol::AgentPlace::Native,
        agents,
    })
}

fn linked(
    fold: &Fold,
) -> (
    crate::runtime::bridge::Bridge,
    std::sync::mpsc::Receiver<super::super::Request>,
) {
    let (send, input) = std::sync::mpsc::channel();
    let (_, receive) = std::sync::mpsc::channel();
    let mut bridge = crate::runtime::bridge::Bridge {
        link: Some(super::super::Link {
            send,
            receive,
            worker: None,
        }),
        connected: true,
        ..crate::runtime::bridge::Bridge::default()
    };
    bridge.composer.replace(fold.catalog(), None);
    (bridge, input)
}

fn asked(input: &std::sync::mpsc::Receiver<super::super::Request>) -> Vec<(HarnessSpot, Key)> {
    input
        .try_iter()
        .filter_map(|request| match request {
            super::super::Request::Models(spot, key) => Some((spot, key)),
            _ => None,
        })
        .collect()
}

#[test]
fn home_asks_once_for_an_installed_listable_harness() {
    let mut fold = fold();
    fold.event(found_here(vec![
        AgentPreset::ClaudeCode,
        AgentPreset::Opencode,
    ]));
    let (mut bridge, input) = linked(&fold);
    for harness in [
        AgentPreset::ClaudeCode,
        AgentPreset::ClaudeCode,
        AgentPreset::Codex,
        AgentPreset::Opencode,
    ] {
        bridge.request_models(harness);
    }
    assert_eq!(
        asked(&input),
        [(
            HarnessSpot::default(),
            (Host::Local, AgentPreset::ClaudeCode)
        )]
    );
    assert_eq!(
        bridge.local_model_listing(AgentPreset::ClaudeCode),
        ModelListing::Listing
    );
    assert_eq!(
        bridge.local_model_listing(AgentPreset::Codex),
        ModelListing::Unavailable
    );
    fold.event(listed(
        AgentPreset::ClaudeCode,
        vec![offer("opus", "Claude Opus", None)],
    ));
    bridge.composer.replace(fold.catalog(), None);
    assert_eq!(
        bridge.local_model_listing(AgentPreset::ClaudeCode),
        ModelListing::Listed
    );
    assert_eq!(
        bridge.local_models(AgentPreset::ClaudeCode)[0].name,
        "Claude Opus"
    );
}

#[test]
fn nothing_is_asked_before_the_harness_is_found_or_while_offline() {
    let mut fold = fold();
    let (mut bridge, input) = linked(&fold);
    bridge.request_models(AgentPreset::Codex);
    assert_eq!(asked(&input), []);
    fold.event(found_here(vec![AgentPreset::Codex]));
    bridge.composer.replace(fold.catalog(), None);
    bridge.connected = false;
    bridge.request_models(AgentPreset::Codex);
    assert_eq!(asked(&input), []);
    bridge.connected = true;
    bridge.request_models(AgentPreset::Codex);
    assert_eq!(asked(&input).len(), 1);
}

#[test]
fn a_failed_or_refused_listing_is_shown_and_not_asked_again() {
    let mut fold = fold();
    fold.event(found_here(vec![
        AgentPreset::Codex,
        AgentPreset::Antigravity,
    ]));
    let (mut bridge, input) = linked(&fold);
    bridge.request_models(AgentPreset::Codex);
    bridge.request_models(AgentPreset::Antigravity);
    assert_eq!(asked(&input).len(), 2);
    fold.event(EventKind::ModelListFailed {
        host: Host::Local,
        harness: AgentPreset::Codex,
        error: "codex is not signed in".into(),
    });
    bridge.composer.replace(fold.catalog(), None);
    bridge.models_refused(
        (Host::Local, AgentPreset::Antigravity),
        "Unknown environment".into(),
    );
    bridge.models_refused((Host::Local, AgentPreset::ClaudeCode), "never asked".into());
    assert_eq!(
        bridge.local_model_listing(AgentPreset::Codex),
        ModelListing::Failed("codex is not signed in")
    );
    assert_eq!(
        bridge.local_model_listing(AgentPreset::Antigravity),
        ModelListing::Failed("Unknown environment")
    );
    assert_eq!(
        bridge.local_model_listing(AgentPreset::ClaudeCode),
        ModelListing::Unavailable
    );
    bridge.request_models(AgentPreset::Codex);
    bridge.request_models(AgentPreset::Antigravity);
    assert_eq!(asked(&input), []);
}

fn settings_with(models: &[(AgentPreset, &[&str])]) -> EventKind {
    let mut settings = krad_domain::Settings::default();
    for (harness, ids) in models {
        settings.harness_models.insert(
            *harness,
            ids.iter().filter_map(|id| ModelId::parse(id)).collect(),
        );
    }
    EventKind::SettingsChanged {
        settings: Box::new(settings),
    }
}

#[test]
fn claude_code_falls_back_to_the_models_saved_in_settings_until_listed() {
    let mut fold = fold();
    fold.event(settings_with(&[
        (AgentPreset::ClaudeCode, &["opus", "sonnet[1m]"]),
        (AgentPreset::Codex, &["gpt-5"]),
    ]));
    let mut shown = Shown::default();
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    let saved: Vec<_> = shown.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(saved, ["opus", "sonnet[1m]"]);
    assert_eq!(shown.models[0].name, krad_domain::model_label("opus"));
    assert_eq!(shown.models[1].context, ContextSize::OneMillion.label());
    let bridge = bridge(&fold);
    assert_eq!(bridge.local_models(AgentPreset::ClaudeCode).len(), 2);
    assert_eq!(bridge.local_models(AgentPreset::Codex), []);
    fold.event(listed(
        AgentPreset::ClaudeCode,
        vec![offer("haiku", "Claude Haiku", None)],
    ));
    shown.replace(fold.catalog(), Some(&summary(AgentPreset::ClaudeCode)));
    let listed: Vec<_> = shown.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(listed, ["haiku"]);
}

#[test]
fn the_open_chat_asks_for_the_models_of_its_own_host_and_harness() {
    let mut fold = fold();
    fold.event(found_here(vec![AgentPreset::Codex]));
    let (mut bridge, input) = linked(&fold);
    let chat = summary(AgentPreset::Codex);
    bridge.summary = Some(std::sync::Arc::new(chat.clone()));
    bridge.request_models_of(&chat);
    bridge.request_models_of(&chat);
    assert_eq!(
        asked(&input),
        [(
            HarnessSpot::at(EnvironmentName::new(ENV.to_owned()), None),
            (Host::Local, AgentPreset::Codex)
        )]
    );
    assert_eq!(bridge.chat_model_listing(&key(LEAD)), ModelListing::Listing);
    assert_eq!(
        bridge.chat_model_listing(&key(BUSY)),
        ModelListing::Unavailable
    );
}

#[test]
fn a_model_moves_or_drops_the_effort_it_does_not_take() -> Result<(), &'static str> {
    use krad_domain::EffortSnap;

    let with = |value: &str, efforts: &[Effort]| ModelOffer {
        efforts: efforts.to_vec(),
        ..offer(value, value, None)
    };
    let mut fold = fold();
    fold.event(listed(
        AgentPreset::Codex,
        vec![
            with("full", &Effort::ALL),
            with("short", &[Effort::Low, Effort::High]),
            with("plain", &[]),
        ],
    ));
    let mut shown = Shown::default();
    shown.replace(fold.catalog(), None);
    let mut chat = summary(AgentPreset::Codex);
    chat.state.effort = Some(Effort::Max);
    let snap = |chat: &SharedChat, model: &str| {
        ModelId::parse(model)
            .map(|model| shown.effort_for(chat, &model))
            .ok_or("invalid model")
    };
    assert_eq!(snap(&chat, "full")?, EffortSnap::Kept);
    assert_eq!(
        snap(&chat, "short")?,
        EffortSnap::Moved {
            from: Effort::Max,
            to: Effort::High
        }
    );
    assert_eq!(snap(&chat, "plain")?, EffortSnap::Dropped(Effort::Max));
    assert_eq!(snap(&chat, "unlisted")?, EffortSnap::Kept);

    let (mut bridge, input, _output) = crate::runtime::bridge::tests::setup();
    bridge.composer = shown;
    chat.tail.chat = bridge.active.clone().ok_or("no active chat")?;
    chat.tail.chat.environment = key(LEAD).environment;
    bridge.active = Some(chat.tail.chat.clone());
    let target = chat.tail.chat.clone();
    bridge.summary = Some(chat.into());
    let model = ModelId::parse("plain").ok_or("invalid model")?;
    let mut view = crate::features::chat::Model::default();
    view.pending_action = Some(crate::features::chat::ComposerAction::SetModel(model));
    bridge.poll(&mut view, Some(target), true);
    let sent: Vec<_> = input
        .try_iter()
        .filter_map(|request| match request {
            crate::runtime::bridge::Request::Configure(_, command) => Some(*command),
            _ => None,
        })
        .collect();
    assert!(matches!(
        sent.as_slice(),
        [
            krad_protocol::ChatCommand::SetEffort { effort: None, .. },
            krad_protocol::ChatCommand::SetModel { .. }
        ]
    ));
    Ok(())
}

#[test]
fn gateway_offers_follow_connection_in_home_and_chat() {
    use krad_domain::{GatewayModel, LoginPlace, Vendor};
    use krad_protocol::GatewayState;

    let mut fold = fold();
    let harness = AgentPreset::Gateway;
    let choice = offer("vendor/model", "Model", None);
    fold.event(EventKind::GatewayChanged {
        state: GatewayState::Ready {
            place: LoginPlace::Keyring,
            models: vec![
                GatewayModel {
                    offer: offer("vendor/other", "Other", None),
                    vendor: Vendor::Other,
                },
                GatewayModel {
                    offer: choice.clone(),
                    vendor: Vendor::Other,
                },
            ],
        },
    });
    assert_eq!(bridge(&fold).local_models(harness), []);
    let choose = |ids: &[&str]| {
        let mut settings = krad_domain::Settings::default();
        settings.gateway.models = ids.iter().filter_map(|id| ModelId::parse(id)).collect();
        EventKind::SettingsChanged {
            settings: Box::new(settings),
        }
    };
    fold.event(choose(&["vendor/model", "missing"]));
    assert_eq!(bridge(&fold).local_models(harness), [choice]);
    let chat = key(LEAD);
    let models = fold.catalog().models(&chat, harness);
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id.as_str(), "vendor/model");
    fold.event(choose(&["vendor/model", "vendor/other"]));
    assert_eq!(
        fold.catalog()
            .models(&chat, harness)
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        ["vendor/model", "vendor/other"]
    );
    fold.event(EventKind::GatewayChanged {
        state: GatewayState::Unset,
    });
    assert_eq!(bridge(&fold).local_models(harness), []);
    assert_eq!(fold.catalog().models(&chat, harness), []);
}

#[test]
fn a_new_feed_discovers_native_agents_without_opening_a_chat() -> std::io::Result<()> {
    let client = InProcess::new(krad_runtime::Runtime::start(
        krad_runtime::RuntimeSetup::default(),
    )?);
    let (stop, stopped) = std::sync::mpsc::channel();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            follow(&client, &stopped, |catalog| {
                if catalog.listings.installed(&Host::Local, AgentPreset::Shell) {
                    let _ = send.send(());
                }
            });
        });
        let detected = receive.recv_timeout(REPLY_TIMEOUT);
        drop(stop);
        assert!(detected.is_ok());
    });
    Ok(())
}

#[test]
fn applied_settings_and_home_agree_on_the_model_after_catalog_updates() -> Result<(), &'static str>
{
    let harness = AgentPreset::Codex;
    let mut settings = krad_domain::Settings {
        default_harness: harness,
        ..krad_domain::Settings::default()
    };
    let id = ModelId::parse("preferred").ok_or("model")?;
    settings
        .model_preferences
        .defaults
        .insert(harness, id.clone());
    let mut fold = fold();
    fold.event(found_here(vec![harness]));
    fold.event(EventKind::SettingsChanged {
        settings: Box::new(settings.clone()),
    });
    fold.event(listed(harness, vec![offer("preferred", "Preferred", None)]));
    let bridge = bridge(&fold);
    let saved = crate::features::settings::Model::from_settings(settings);
    let expected = saved.new_chat_defaults(&[harness], |agent| bridge.local_models(agent));
    let mut home = crate::features::chat::start::Model::default();
    home.draft.replace_text("unsent");
    assert!(bridge.sync_defaults(&mut home));
    assert_eq!(home.harness, expected.harness);
    assert_eq!(home.choice, expected.choice.model);
    assert_eq!(home.choice, Some(id));
    assert!(!bridge.sync_defaults(&mut home));
    assert_eq!(home.draft.text, "unsent");
    Ok(())
}

#[test]
fn runtime_font_changes_reach_rune_and_clearing_restores_the_bundled_families() {
    let mut settings = krad_domain::Settings::default();
    settings.interface_font.family = Some(" Custom Sans ".into());
    settings.editor_font.family = Some("Custom Mono".into());
    settings.editor_font.size = Some(krad_domain::FontSize::new(21));
    let mut feed = fold();
    feed.event(EventKind::SettingsChanged {
        settings: Box::new(settings),
    });
    let mut bridge = bridge(&feed);
    let mut rt = rune::Runtime::new(
        (),
        |(), _| rune::el(),
        (100., 100.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.update(|(), tx| bridge.apply_fonts(tx));
    rt.frame(0.);
    assert_eq!(rt.font_families(), ("Custom Sans", "Custom Mono"));
    assert_eq!(bridge.code_size(), Some(krad_domain::FontSize::new(21)));
    bridge.composer.replace(feed.catalog(), None);
    assert!(bridge.composer.pending_fonts.is_none());
    feed.event(settings_with(&[]));
    bridge.composer.replace(feed.catalog(), None);
    rt.update(|(), tx| bridge.apply_fonts(tx));
    rt.frame(0.);
    assert_eq!(rt.font_families(), crate::FONT_FAMILIES);
    assert_eq!(bridge.code_size(), None);
}

impl crate::runtime::bridge::Bridge {
    pub(crate) fn with_test_offer(harness: AgentPreset, id: &str) -> Self {
        let mut feed = Fold::default();
        feed.event(listed(harness, vec![offer(id, "Test model", None)]));
        bridge(&feed)
    }
}
mod usage_bar;
