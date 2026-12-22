use futures::executor::block_on;
use futures::StreamExt as _;
use krad_domain::{
    AgentState, ArchiveRetention, ArchivedChat, ArchivedSession, ArchivedSessionId, BudgetStatus,
    ChatBookmarks, ChatCheckpoints, ChatChoice, EnvironmentChange, EnvironmentData,
    EnvironmentEdit, EnvironmentName, GroupEdit, GroupId, NodeEdit, NodeField, ReportedUsage,
    ResumeId, RuntimeState, SessionLook, SessionSpec, Settings, SpendSettings, TerminalId,
    TokenUsage, UsageReport, UsdCost,
};
use krad_protocol::{
    Command, EnvironmentCommand, ErrorCode, EventKind, Feed, Reply, RuntimeCommand, Scope,
    SettingsCommand, SpendingCrossed,
};
use krad_runtime::{
    EnvironmentsSetup, EventReceiver, ManualClock, Runtime, RuntimeClock, RuntimeHandle,
    RuntimeSetup, SettingsSetup,
};
use krad_store::{open_layout_in, LayoutFile};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

type TestResult = Result<(), Box<dyn Error>>;

const FEED_ENDED: &str = "the feed ended";
const NOT_A_SNAPSHOT: &str = "the feed did not start from a snapshot";
const CHAT: TerminalId = TerminalId(1);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "krad-runtime-environments-{name}-{}",
            std::process::id()
        ));
        drop(std::fs::remove_dir_all(&dir));
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn name(raw: &str) -> EnvironmentName {
    EnvironmentName::new(raw.to_owned())
}

fn start(state: RuntimeState, dir: &Path) -> Result<RuntimeHandle, Box<dyn Error>> {
    Ok(Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state,
            file: Some(LayoutFile::State.path_in(dir)),
        },
        ..RuntimeSetup::default()
    })?)
}

fn send(runtime: &RuntimeHandle, command: EnvironmentCommand) -> Result<Reply, Box<dyn Error>> {
    send_command(runtime, Command::Environments(command))
}

fn send_command(runtime: &RuntimeHandle, command: Command) -> Result<Reply, Box<dyn Error>> {
    Ok(block_on(runtime.send(runtime.next_request(), command))?)
}

fn edit_command(environment: &EnvironmentName, edit: EnvironmentEdit) -> Command {
    (environment.clone(), edit).into()
}

fn subscribed(
    runtime: &RuntimeHandle,
) -> Result<(EventReceiver, Vec<EnvironmentData>), Box<dyn Error>> {
    let mut events = runtime.subscribe();
    match block_on(events.next()).ok_or(FEED_ENDED)? {
        Feed::Snapshot(snapshot) => Ok((events, snapshot.environments)),
        Feed::Event(_) => Err(NOT_A_SNAPSHOT.into()),
    }
}

fn events_until_pong(
    runtime: &RuntimeHandle,
    events: &mut EventReceiver,
) -> Result<Vec<EventKind>, Box<dyn Error>> {
    let marker = runtime.next_request();
    drop(block_on(
        runtime.send(marker, Command::Runtime(RuntimeCommand::Ping)),
    )?);
    let mut heard = Vec::new();
    loop {
        match block_on(events.next()).ok_or(FEED_ENDED)? {
            Feed::Event(event) => match event.kind {
                EventKind::Pong { request } if request == marker => return Ok(heard),
                kind => heard.push(kind),
            },
            Feed::Snapshot(_) => return Err(NOT_A_SNAPSHOT.into()),
        }
    }
}

fn mirrored(mut mirror: Vec<EnvironmentData>, events: Vec<EventKind>) -> Vec<EnvironmentData> {
    for kind in events {
        match kind {
            EventKind::EnvironmentOpened { environment } => {
                match mirror.iter_mut().find(|kept| kept.name == environment.name) {
                    Some(kept) => *kept = *environment,
                    None => mirror.push(*environment),
                }
            }
            EventKind::EnvironmentClosed { environment } => {
                mirror.retain(|kept| kept.name != environment);
            }
            EventKind::EnvironmentsOrdered { order } => {
                mirror.sort_by_key(|kept| order.iter().position(|name| *name == kept.name));
            }
            EventKind::EnvironmentChanged {
                environment,
                changes,
                ..
            } => {
                if let Some(kept) = mirror.iter_mut().find(|kept| kept.name == environment) {
                    for change in changes {
                        kept.apply(change);
                    }
                }
            }
            _ => {}
        }
    }
    mirror
}

fn payments() -> Result<EnvironmentData, Box<dyn Error>> {
    let mut environment = EnvironmentData::empty(name("payments"));
    let group = environment.add_group(PathBuf::from("/work/api"), None);
    environment
        .nodes
        .push(serde_json::from_value(serde_json::json!({
            "id": CHAT.0, "title": "claude", "state": "Idle", "kind": "Chat", "group": group.0
        }))?);
    environment.next_id = CHAT.0 + 1;
    environment.enter_sessions();
    environment.new_session(Some(group), SessionSpec::default());
    Ok(environment)
}

fn edits() -> Vec<EnvironmentEdit> {
    vec![
        NodeEdit::Set {
            terminal: CHAT,
            field: NodeField::State(AgentState::Working),
        }
        .into(),
        GroupEdit::Add {
            group: GroupId(2),
            root: PathBuf::from("/work/web"),
            worktree: None,
        }
        .into(),
    ]
}

fn edited(before: &EnvironmentData, edits: &[EnvironmentEdit]) -> EnvironmentData {
    let mut after = before.clone();
    after.title = Some("Payments".to_owned());
    for edit in edits {
        after.edit(edit);
    }
    after
}

fn commands_toward(before: &EnvironmentData, edits: Vec<EnvironmentEdit>) -> Vec<Command> {
    let titled = EnvironmentData {
        title: Some("Payments".to_owned()),
        ..before.clone()
    };
    let mut commands = vec![Command::Environments(EnvironmentCommand::Change {
        environment: before.name.clone(),
        changes: EnvironmentChange::between(before, &titled),
    })];
    commands.extend(
        edits
            .into_iter()
            .map(|edit| edit_command(&before.name, edit)),
    );
    commands
}

#[test]
fn environment_commands_persist_and_a_restarted_runtime_restores_them() -> TestResult {
    let folder = Folder::new("restart");
    let runtime = start(RuntimeState::default(), &folder.0)?;
    let opened = payments()?;
    let changed = edited(&opened, &edits());
    let scratch = EnvironmentData::empty(name("scratch"));
    for command in [
        EnvironmentCommand::Open {
            environment: Box::new(opened.clone()),
        },
        EnvironmentCommand::Open {
            environment: Box::new(scratch.clone()),
        },
    ] {
        assert_eq!(send(&runtime, command)?, Reply::Accepted);
    }
    for command in commands_toward(&opened, edits()) {
        assert_eq!(send_command(&runtime, command)?, Reply::Accepted);
    }
    let order = EnvironmentCommand::Order {
        order: vec![scratch.name.clone(), opened.name.clone()],
    };
    assert_eq!(send(&runtime, order)?, Reply::Accepted);
    let mut restored_payments = changed.clone();
    restored_payments.restart();
    let expected = vec![scratch.clone(), restored_payments];
    block_on(runtime.settle())?;
    let state = open_layout_in(&folder.0).layout.state;
    assert_eq!(state.environments, vec![scratch, changed]);
    drop(runtime);
    let restarted = start(state, &folder.0)?;
    let (_, restored) = subscribed(&restarted)?;
    assert_eq!(restored, expected);
    assert_eq!(
        block_on(restarted.snapshot(Scope::Runtime))?.environments,
        expected
    );
    Ok(())
}

#[test]
fn the_event_stream_rebuilds_the_runtime_state_on_a_mirror() -> TestResult {
    let folder = Folder::new("mirror");
    let seeded = payments()?;
    let runtime = start(
        RuntimeState {
            environments: vec![seeded.clone()],
            ..RuntimeState::default()
        },
        &folder.0,
    )?;
    let (mut events, start_state) = subscribed(&runtime)?;
    assert_eq!(start_state, vec![seeded.clone()]);
    let removal: EnvironmentEdit = GroupEdit::Remove { group: GroupId(1) }.into();
    let removed = edited(&seeded, &[edits(), vec![removal.clone()]].concat());
    for command in commands_toward(&seeded, edits()) {
        assert_eq!(send_command(&runtime, command)?, Reply::Accepted);
    }
    for command in [
        EnvironmentCommand::Open {
            environment: Box::new(EnvironmentData::empty(name("docs"))),
        },
        EnvironmentCommand::Order {
            order: vec![name("docs")],
        },
        EnvironmentCommand::Close {
            environment: name("docs"),
        },
    ] {
        assert_eq!(send(&runtime, command)?, Reply::Accepted);
    }
    assert_eq!(
        send_command(&runtime, edit_command(&seeded.name, removal))?,
        Reply::Accepted
    );
    let heard = events_until_pong(&runtime, &mut events)?;
    assert!(heard.iter().any(|kind| matches!(
        kind,
        EventKind::EnvironmentChanged { changes, .. }
            if changes.contains(&EnvironmentChange::GroupRemoved { id: GroupId(1) })
                && changes.contains(&EnvironmentChange::NodeRemoved { id: CHAT })
    )));
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?.environments;
    assert_eq!(mirrored(start_state, heard), snapshot);
    assert_eq!(snapshot, vec![removed]);
    Ok(())
}

#[test]
fn a_change_to_an_unknown_environment_is_refused() -> TestResult {
    let folder = Folder::new("unknown");
    let runtime = start(RuntimeState::default(), &folder.0)?;
    let reply = send(
        &runtime,
        EnvironmentCommand::Change {
            environment: name("nowhere"),
            changes: vec![EnvironmentChange::NextId { next: 2 }],
        },
    )?;
    assert!(matches!(
        reply,
        Reply::Refused {
            code: ErrorCode::NotFound,
            ..
        }
    ));
    Ok(())
}

fn spent(cents: u64) -> UsageReport {
    UsageReport::Added(ReportedUsage {
        tokens: TokenUsage::default(),
        cost: Some(UsdCost::from_nanos(cents * NANOS_PER_CENT)),
        model: None,
    })
}

const NANOS_PER_CENT: u64 = 10_000_000;
const BUDGET_CENTS: u64 = 100;

#[test]
fn recorded_usage_reaches_the_chat_and_a_crossed_budget_is_told_once() -> TestResult {
    let folder = Folder::new("spend");
    let environment = payments()?;
    let runtime = start(
        RuntimeState {
            environments: vec![environment.clone()],
            ..RuntimeState::default()
        },
        &folder.0,
    )?;
    let (mut events, _) = subscribed(&runtime)?;
    let spending = SpendSettings {
        group_budget: Some(UsdCost::from_nanos(BUDGET_CENTS * NANOS_PER_CENT)),
        ..SpendSettings::default()
    };
    let record = |cents| EnvironmentCommand::RecordUsage {
        environment: environment.name.clone(),
        chat: CHAT,
        report: spent(cents),
        spending: spending.clone(),
    };
    assert_eq!(send(&runtime, record(BUDGET_CENTS * 2))?, Reply::Accepted);
    assert_eq!(send(&runtime, record(1))?, Reply::Accepted);
    let heard = events_until_pong(&runtime, &mut events)?;
    let crossed: Vec<&SpendingCrossed> = heard
        .iter()
        .filter_map(|kind| match kind {
            EventKind::SpendingCrossed(crossed) => Some(crossed),
            _ => None,
        })
        .collect();
    assert_eq!(crossed.len(), 1);
    assert_eq!(crossed[0].status, BudgetStatus::Exceeded);
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?.environments;
    assert_eq!(
        snapshot[0].chat_spend(CHAT).cost,
        UsdCost::from_nanos((BUDGET_CENTS * 2 + 1) * NANOS_PER_CENT)
    );
    Ok(())
}

fn old_archived(id: u64, days_old: u64) -> Result<ArchivedSession, Box<dyn Error>> {
    Ok(ArchivedSession {
        id: ArchivedSessionId(id),
        name: format!("old-{id}"),
        group: GroupId(1),
        look: SessionLook::default(),
        closed: SystemTime::now() - Duration::from_hours(24 * days_old),
        chats: vec![ArchivedChat {
            terminal: TerminalId(id + 10),
            title: "chat".to_owned(),
            harness: krad_domain::AgentPreset::ClaudeCode,
            resume: "resume".parse::<ResumeId>().map_err(|_| "bad resume id")?,
            choice: ChatChoice::default(),
            bookmarks: ChatBookmarks::default(),
            checkpoints: ChatCheckpoints::default(),
        }],
        shells: Vec::new(),
        files: Vec::new(),
        lead: None,
        workers: Vec::new(),
        cloud: None,
    })
}

#[test]
fn expired_archive_is_swept_at_startup_and_when_retention_changes() -> TestResult {
    let folder = Folder::new("archive-sweep");
    let mut env = payments()?;
    env.archive.sessions.push(old_archived(1, 40)?);
    env.archive.sessions.push(old_archived(2, 10)?);
    let runtime = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![env],
                ..RuntimeState::default()
            },
            file: Some(LayoutFile::State.path_in(&folder.0)),
        },
        settings: SettingsSetup {
            settings: Settings {
                archive_retention: ArchiveRetention::ThirtyDays,
                ..Settings::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    assert_eq!(snapshot.environments[0].archive.sessions.len(), 1);
    assert_eq!(
        snapshot.environments[0].archive.sessions[0].id,
        ArchivedSessionId(2)
    );
    let updated = Settings {
        archive_retention: ArchiveRetention::SevenDays,
        ..Settings::default()
    };
    assert_eq!(
        send_command(
            &runtime,
            Command::Settings(SettingsCommand::Save {
                settings: Box::new(updated),
            })
        )?,
        Reply::Accepted
    );
    let after = block_on(runtime.snapshot(Scope::Runtime))?;
    assert_eq!(after.environments[0].archive.sessions, []);
    Ok(())
}

const PAST_RETENTION: Duration = Duration::from_hours(24 * 21);

#[test]
fn an_archive_expires_on_a_tick_once_the_clock_passes_its_retention() -> TestResult {
    let mut env = payments()?;
    env.archive.sessions.push(old_archived(1, 10)?);
    let clock = ManualClock::starting_at(SystemTime::now());
    let runtime = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![env],
                ..RuntimeState::default()
            },
            file: None,
        },
        settings: SettingsSetup {
            settings: Settings {
                archive_retention: ArchiveRetention::ThirtyDays,
                ..Settings::default()
            },
            file: None,
        },
        clock: RuntimeClock::from(clock.clone()),
        ..RuntimeSetup::default()
    })?;
    runtime.tick();
    let kept = block_on(runtime.snapshot(Scope::Runtime))?;
    assert_eq!(kept.environments[0].archive.sessions.len(), 1);
    clock.advance(PAST_RETENTION);
    runtime.tick();
    let swept = block_on(runtime.snapshot(Scope::Runtime))?;
    assert_eq!(swept.environments[0].archive.sessions, []);
    Ok(())
}

#[path = "environments/answers.rs"]
mod answers;

#[cfg(unix)]
#[path = "environments/client_saves.rs"]
mod client_saves;

#[path = "environments/linked_sessions.rs"]
mod linked_sessions;
