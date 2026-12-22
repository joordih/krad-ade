use super::*;
use krad_chat::{new_session_id, BusVars, ChatBackend, LiveConfig, LiveSession, Runner};
use krad_domain::{AgentPreset, Host};
use krad_host::HostLink;
use krad_protocol::AgentRef;
use krad_runtime::{
    ChatBrief, ChatLaunch, ChatPlace, ChatStart, PreparedLaunch, TerminalLaunch, TerminalPlace,
};

const SHELL: &str = "/bin/sh";
const SPOKEN: &str = "ready";
const SPEAKING: [&str; 2] = ["-c", "echo ready; sleep 30"];
const SHOWN_LINES: usize = 10;
const WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
const SILENT: &str = "the terminal never spoke";
const FAKE_CLAUDE: &str = "../krad-chat/tests/fixtures/fake-harness/claude";
const FIRST_SHELL: TerminalId = TerminalId(5);
const SECOND_SHELL: TerminalId = TerminalId(6);

fn start_saving(
    state: RuntimeState,
    dir: &Path,
    after_client_edits: bool,
) -> Result<RuntimeHandle, Box<dyn Error>> {
    Ok(Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state,
            file: Some(LayoutFile::State.path_in(dir)),
        },
        save_after_client_edits: after_client_edits,
        ..RuntimeSetup::default()
    })?)
}

fn seeded(environment: &EnvironmentData) -> RuntimeState {
    RuntimeState {
        environments: vec![environment.clone()],
        ..RuntimeState::default()
    }
}

fn place(environment: &EnvironmentData, terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: environment.name.clone(),
        terminal,
    }
}

fn shell() -> TerminalLaunch {
    TerminalLaunch {
        program: SHELL.to_owned(),
        args: SPEAKING.map(str::to_owned).to_vec(),
        cwd: None,
        vars: Vec::new(),
        place: TerminalPlace::Here,
        harness: None,
        prefill: Vec::new(),
        typed: None,
        tap: None,
    }
}

fn fake_claude(harness: &str) -> ChatStart {
    let runner = Runner::Native(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(harness));
    ChatStart {
        harness: AgentPreset::ClaudeCode,
        brief: ChatBrief::default(),
        prepared: Some(PreparedLaunch {
            launch: ChatLaunch::from(ChatBackend::Claude(LiveConfig {
                runner,
                model: None,
                cwd: std::env::temp_dir(),
                system_prompt: None,
                effort: None,
                permission_mode: None,
                bus_vars: BusVars::default(),
                tools_cli: None,
                usage_budget: std::sync::Arc::default(),
            })),
            place: ChatPlace {
                host: Host::Local,
                link: HostLink::Local,
                root: None,
                cloud: None,
            },
        }),
        session: LiveSession::Start(new_session_id()),
        messages: Vec::new(),
        queued: Vec::new(),
        notices: Vec::new(),
    }
}

fn speaks(runtime: &RuntimeHandle, terminal: &AgentRef) -> TestResult {
    let deadline = std::time::Instant::now() + WAIT;
    while std::time::Instant::now() < deadline {
        let lines = block_on(runtime.terminal_lines(terminal.clone(), SHOWN_LINES))?;
        if lines.is_some_and(|lines| lines.iter().any(|line| line.contains(SPOKEN))) {
            return Ok(());
        }
        std::thread::sleep(POLL);
    }
    Err(SILENT.into())
}

fn settled(runtime: &RuntimeHandle) -> TestResult {
    assert_eq!(block_on(runtime.settle())?, Reply::Accepted);
    Ok(())
}

fn rename(environment: &EnvironmentData, to: &str) -> Command {
    edit_command(
        &environment.name,
        GroupEdit::Rename {
            group: GroupId(1),
            name: to.to_owned(),
        }
        .into(),
    )
}

fn saved_group_name(dir: &Path) -> Option<String> {
    open_layout_in(dir)
        .layout
        .state
        .environments
        .first()?
        .group(GroupId(1))
        .map(|group| group.name.clone())
}

#[test]
fn only_an_effective_client_edit_saves_and_each_save_disarms_again() -> TestResult {
    let folder = Folder::new("client-saves");
    let file = LayoutFile::State.path_in(&folder.0);
    let environment = payments()?;
    let runtime = start_saving(seeded(&environment), &folder.0, true)?;
    let first = place(&environment, FIRST_SHELL);
    drop(runtime.open_terminal(first.clone(), shell()));
    speaks(&runtime, &first)?;
    runtime.open_chat(place(&environment, CHAT), fake_claude(FAKE_CLAUDE));
    let mut forged = environment.clone();
    forged.nodes.clear();
    let ignored = EnvironmentCommand::Change {
        environment: environment.name.clone(),
        changes: EnvironmentChange::between(&environment, &forged),
    };
    assert_eq!(send(&runtime, ignored)?, Reply::Accepted);
    let unchanged = EnvironmentCommand::Order {
        order: vec![environment.name.clone()],
    };
    assert_eq!(send(&runtime, unchanged)?, Reply::Accepted);
    settled(&runtime)?;
    assert!(!file.exists());

    assert_eq!(
        send_command(&runtime, rename(&environment, "payments-api"))?,
        Reply::Accepted
    );
    settled(&runtime)?;
    assert_eq!(saved_group_name(&folder.0).as_deref(), Some("payments-api"));

    std::fs::remove_file(&file)?;
    let second = place(&environment, SECOND_SHELL);
    drop(runtime.open_terminal(second.clone(), shell()));
    speaks(&runtime, &second)?;
    settled(&runtime)?;
    assert!(!file.exists());

    let titled = EnvironmentCommand::Change {
        environment: environment.name.clone(),
        changes: vec![EnvironmentChange::Title {
            title: Some("Payments".to_owned()),
        }],
    };
    assert_eq!(send(&runtime, titled)?, Reply::Accepted);
    settled(&runtime)?;
    let saved = open_layout_in(&folder.0).layout.state;
    let kept = saved.environments.first().ok_or("payments is saved")?;
    assert_eq!(kept.title.as_deref(), Some("Payments"));
    assert!(kept.meta.contains_key(&SECOND_SHELL));
    Ok(())
}

#[test]
fn by_default_a_passive_change_still_saves() -> TestResult {
    let folder = Folder::new("passive-saves");
    let environment = payments()?;
    let runtime = start_saving(seeded(&environment), &folder.0, false)?;
    let first = place(&environment, FIRST_SHELL);
    drop(runtime.open_terminal(first.clone(), shell()));
    speaks(&runtime, &first)?;
    settled(&runtime)?;
    let saved = open_layout_in(&folder.0).layout.state;
    let kept = saved.environments.first().ok_or("payments is saved")?;
    assert!(kept.meta.contains_key(&FIRST_SHELL));
    Ok(())
}

#[test]
fn removing_a_project_closes_its_shell_and_persists_the_removal() -> TestResult {
    let dir = Folder::new("remove-project");
    let mut env = payments()?;
    let group = GroupId(1);
    env.nodes.push(serde_json::from_value(serde_json::json!({
        "id": FIRST_SHELL.0, "title": "shell", "state":"Idle", "group": group.0
    }))?);
    env.next_id = FIRST_SHELL.0 + 1;
    env.enter_sessions();
    let runtime = start_saving(seeded(&env), &dir.0, true)?;
    let terminal = place(&env, FIRST_SHELL);
    drop(runtime.open_terminal(terminal.clone(), shell()));
    speaks(&runtime, &terminal)?;
    let remove = edit_command(&env.name, GroupEdit::Remove { group }.into());
    assert_eq!(send_command(&runtime, remove)?, Reply::Accepted);
    settled(&runtime)?;
    assert!(block_on(runtime.terminal_lines(terminal, SHOWN_LINES))?.is_none());
    let state = open_layout_in(&dir.0).layout.state;
    let kept = state.environments.first().ok_or("missing workspace")?;
    assert!(kept.group(group).is_none());
    assert_eq!(kept.nodes.len(), 0);
    Ok(())
}

#[test]
fn an_unanswered_chat_prevents_project_removal() -> TestResult {
    const ASK: &str = "tests/fixtures/fake-harness/claude-ask";
    let dir = Folder::new("remove-busy");
    let env = payments()?;
    let runtime = start_saving(seeded(&env), &dir.0, true)?;
    let chat = place(&env, CHAT);
    runtime.open_chat(chat.clone(), fake_claude(ASK));
    let prompt = Command::Chat(krad_protocol::ChatCommand::Send {
        chat: chat.clone(),
        prompt: krad_domain::Prompt::from("List it"),
    });
    assert_eq!(send_command(&runtime, prompt)?, Reply::Accepted);
    let waiting = || -> Result<bool, Box<dyn Error>> {
        Ok(block_on(runtime.snapshot(Scope::Runtime))?
            .chats
            .iter()
            .any(|c| c.tail.chat == chat && !c.asks.is_empty()))
    };
    let deadline = std::time::Instant::now() + WAIT;
    while !waiting()? {
        assert!(std::time::Instant::now() < deadline, "missing question");
        std::thread::sleep(POLL);
    }
    let remove = edit_command(&env.name, GroupEdit::Remove { group: GroupId(1) }.into());
    assert!(matches!(
        send_command(&runtime, remove)?,
        Reply::Refused {
            code: ErrorCode::Busy,
            ..
        }
    ));
    let close = EnvironmentCommand::Close {
        environment: env.name.clone(),
    };
    assert!(matches!(
        send(&runtime, close)?,
        Reply::Refused {
            code: ErrorCode::Busy,
            ..
        }
    ));
    assert!(waiting()?);
    let (_, current) = subscribed(&runtime)?;
    assert!(current[0].group(GroupId(1)).is_some());
    Ok(())
}

#[test]
fn closing_a_workspace_stops_only_its_terminals() -> TestResult {
    let dir = Folder::new("workspace-terminals");
    let env = payments()?;
    let other = EnvironmentData::empty(name("other"));
    let mut state = seeded(&env);
    state.environments.push(other.clone());
    let runtime = start_saving(state, &dir.0, true)?;
    let first = place(&env, FIRST_SHELL);
    let second = place(&other, FIRST_SHELL);
    for terminal in [&first, &second] {
        drop(runtime.open_terminal(terminal.clone(), shell()));
        speaks(&runtime, terminal)?;
    }
    let close = EnvironmentCommand::Close {
        environment: env.name,
    };
    assert_eq!(send(&runtime, close)?, Reply::Accepted);
    settled(&runtime)?;
    assert!(block_on(runtime.terminal_lines(first, SHOWN_LINES))?.is_none());
    speaks(&runtime, &second)?;
    let state = open_layout_in(&dir.0).layout.state;
    assert_eq!(state.environments.len(), 1);
    assert_eq!(state.environments[0].name, other.name);
    Ok(())
}
