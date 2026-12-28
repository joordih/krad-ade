//! Offscreen-only fixtures. Use the session view without polling a profile or starting a runtime.
use super::Scene;
use crate::runtime::connect::{Invite, Place, Reach, Status};
use crate::runtime::extensions::{Activity, Dock, Phase, Status as ProgramStatus};
use crate::{
    features::{chat::WorkerKind, settings::Model as Preferences, subagents::Subagent},
    runtime::chat::feed::{SharedChat, SharedPage},
    runtime::profile::{Environment, Group, Pane, Profile, Session},
    shell::SettingsPage,
    ui::Load,
    Page, State,
};
use krad_domain::{
    AgentPreset, AgentTool, AnswerPart, ArtifactId, ArtifactInfo, ArtifactTool, ArtifactVersion,
    AskKind, ChatImage, ChatMessage, ContextOrigin, ContextSource, Effort, EnvironmentName,
    ExtensionEntry, ExtensionFingerprint, ExtensionSource, ImageFormat, McpServer, McpServerState,
    McpTransport, Mention, NodeKind, PairedDevice, PairingPermissions, PermissionMode, Prompt,
    PromptAsker, PromptForm, PromptItem, PromptSpec, RunnerCli, RunnerLogin, SavedArtifact,
    SessionId, Settings, ShownOutput, Speaker, TerminalId, ToolCall, ToolKind, ToolUseId,
    WhenNobody, WorkerOutcome, WorkerReport,
};
use krad_extensions::api::{
    manifest::{ExtensionManifest, Placement},
    view::Tone,
};
use krad_extensions::index::{ExtensionIndex, IndexOrigin, LoadedIndex};
use krad_extensions::program::InstalledExtension;
use krad_extensions::{Inspected, ManifestSummary};
use krad_protocol::{
    AgentRef, ChatAsk, ChatAskId, ChatContext, ChatState, CliLogin, PendingPrompt, PromptId,
    RunnerLogins,
};
use krad_store::{FileView, SideTab};
use std::net::IpAddr;

const SAMPLE_COMMIT: &str = "1111111111111111111111111111111111111111";
const SAMPLE_INDEX_AGE: std::time::Duration = std::time::Duration::from_mins(12);
const SAMPLE_FAILURE: &str = "Node.js is needed but was not found.";
const SAMPLE_MANIFEST: &str = r#"{
    "id": "presence", "name": "Presence", "version": "0.1.0", "api": "1.3",
    "program": {"placement": "environment", "runtime": "node", "args": ["main.js"]},
    "contributes": {
        "command": [{"id": "toggle", "title": "Presence: Pause"}],
        "titlebar_item": [
            {"id": "toggle", "title": "Presence", "icon": "plug", "side": "right", "command": "toggle"},
            {"id": "play", "title": "Play", "icon": "play", "side": "left", "command": "toggle"},
            {"id": "player", "title": "Player", "icon": "chevron-down", "side": "right", "view": "player"}
        ],
        "view": [{"id": "player", "title": "Player", "zone": "popover", "icon": "play"}]
    }
}"#;
const SAMPLE_ROOT: &str = "/sample";
const SAMPLE_VIEW: &str = include_str!("extension_popover.json");
const SAMPLE_TREE: &str = include_str!("extension_tree.json");
const SAMPLE_PARTS: &str = include_str!("extension_parts.json");
const SAMPLE_ROWS: &str = include_str!("extension_rows.json");
const SAMPLE_SIDEBAR: &str = r#"{
    "id": "docker", "name": "Docker", "version": "0.1.0", "api": "1.0",
    "program": {"placement": "app", "runtime": "node", "args": ["main.js"]},
    "contributes": {
        "view": [{"id": "containers", "title": "Containers", "zone": "sidebar", "icon": "layers"}]
    }
}"#;
const SAMPLE_INDEX: &str = r#"{"extensions":[
    {"id":"docker","name":"Docker","description":"Containers, images and Compose projects from the Docker CLI.",
     "repository":"https://example.com/docker.git","commit":"2222222222222222222222222222222222222222",
     "api":"1.0","tags":["containers"]},
    {"id":"music","name":"Music","description":"Playback controls in the titlebar.",
     "repository":"https://example.com/music.git","commit":"2222222222222222222222222222222222222222",
     "api":"1.0","tags":["audio","titlebar"]},
    {"id":"weather","name":"Weather","description":"The forecast in the sidebar.",
     "repository":"https://example.com/weather.git","commit":"1111111111111111111111111111111111111111",
     "api":"1.0"},
    {"id":"later","name":"Later","description":"Built for a newer extension API.",
     "repository":"https://example.com/later.git","commit":"2222222222222222222222222222222222222222",
     "api":"99.0"}]}"#;
const LONG_NOTE: &str =
    "The branch of the rotation is only for the one who has the fourth task, so leave it alone";
const LONG_SCRIPT: &str =
    "python3 - <<'E'\nfor path in paths:\n    text = open(path).read()\n    print(text)\nE";
const CODE_LIFETIME: std::time::Duration = std::time::Duration::from_mins(10);
pub(crate) const SCENES: &[Scene] = &[
    ("context", |s| show(s, false)),
    ("context-raw", |s| show(s, true)),
    ("side-terminal", |s| side(s, SideTab::Terminal, false)),
    ("side-changes", |s| changes(s, FileView::Tree)),
    ("side-changes-list", |s| changes(s, FileView::List)),
    ("side-files", |s| {
        side(s, SideTab::Files, false);
        s.home.snapshot_browser();
    }),
    ("chat-images", chat_images),
    ("answer-images", answer_images),
    ("side-menu", |s| side(s, SideTab::Changes, true)),
    ("chat-tools", chat_tools),
    ("subagents", |s| {
        subagents(s, true);
        s.home.detail.show_agents();
    }),
    ("subagent-chat", open_subagent),
    ("subagent-modes", |s| {
        open_subagent(s);
        s.home.subagent_chat_mut().snapshot_modes();
    }),
    ("artifacts", artifacts),
    ("chat-markdown", super::answer::show),
    ("question", question),
    ("settings-runners", runners),
    ("settings-connect", connect),
    ("settings-extensions", extensions),
    ("settings-extension-program", extension_program),
    ("extensions", running_extension),
    ("extension-popover", extension_popover),
    ("extension-tree", |s| {
        extension_dock(s, SAMPLE_TREE, Dock::Sidebar);
    }),
    ("extension-parts", |s| {
        extension_dock(s, SAMPLE_PARTS, Dock::Sidebar);
    }),
    ("extension-side", |s| {
        extension_dock(s, SAMPLE_TREE, Dock::SidePanel);
    }),
    ("extension-utilities", |s| {
        extension_dock(s, SAMPLE_TREE, Dock::Utilities);
    }),
    ("settings-connect-local", connect_local),
    ("settings-skills", |s| preferences(s, SettingsPage::Skills)),
    ("settings-mcp", |s| {
        preferences(s, SettingsPage::McpServers { is_adding: true });
    }),
];

fn open_subagent(s: &mut State) {
    subagents(s, false);
    s.home.open_subagent(&AgentRef {
        environment: EnvironmentName::new("main".into()),
        terminal: TerminalId(8),
    });
}

fn question(s: &mut State) {
    subagents(s, false);
    let items = [
        ("move", "Move it with the uncommitted changes"),
        ("move-committed", "Move it without the uncommitted changes"),
        ("stay", "Stay on this computer"),
    ]
    .map(|(id, title)| PromptItem::new(id, title));
    s.home.bridge.snapshot_question(PendingPrompt {
        prompt: PromptId(1),
        spec: PromptSpec {
            title: "Move \u{201c}Login\u{201d} to forge?".into(),
            detail: Some(
                "It moves when its agents finish their turns, and goes on there.\n\nRun the slow tests"
                    .into(),
            ),
            form: PromptForm::Choice {
                items: items.into(),
                allow_other: false,
            },
            timeout_secs: 60,
            when_nobody: WhenNobody::Wait,
            asker: PromptAsker::Agent {
                environment: EnvironmentName::new("main".into()),
                terminal: TerminalId(8),
            },
        },
    });
}

fn connect(s: &mut State) {
    let address = "https://laptop.tailnet.ts.net:7421";
    let machine = Some([100, 101, 102, 103].into());
    served(s, Place::Tailnet, address, machine);
}

fn connect_local(s: &mut State) {
    served(s, Place::ThisComputer, "http://127.0.0.1:7421", None);
}

fn served(s: &mut State, place: Place, address: &str, machine: Option<IpAddr>) {
    let (Ok(install), Ok(device), Ok(code)) = (
        "web-0123456789ab".parse(),
        "iPhone".parse(),
        "ABCD2345".parse(),
    ) else {
        return;
    };
    let now = std::time::SystemTime::now();
    let phone = PairedDevice {
        install,
        device,
        paired_at: now.into(),
        last_used: Some(now.into()),
        permissions: PairingPermissions::default(),
    };
    let status = Status {
        reach: Reach::Serving(place, address.into()),
        devices: vec![phone],
    };
    let invite = Invite {
        address: address.into(),
        machine,
        code,
        expires: (now + CODE_LIFETIME).into(),
    };
    let mut model = Preferences::sample(Settings::default());
    model.sample_connect(status, invite);
    show(s, false);
    s.home.show_settings(SettingsPage::Connect);
    s.home.settings = Load::Ready(model);
}

fn runners(s: &mut State) {
    let mut settings = Settings::default();
    let (Ok(name), Ok(address)) = ("Build box".parse(), "me@build:2200".parse()) else {
        return;
    };
    let runner = settings.cloud.add(name, address);
    let login = |cli, login| CliLogin { cli, login };
    let logins = RunnerLogins {
        runner,
        logins: vec![
            login(RunnerCli::Claude, RunnerLogin::SignedIn),
            login(RunnerCli::Codex, RunnerLogin::SignedOut),
        ],
        claude_token: false,
    };
    let mut model = Preferences::sample(settings);
    model.sample_runner(runner, logins);
    show(s, false);
    s.home.show_settings(SettingsPage::CloudRunners);
    s.home.settings = Load::Ready(model);
}

fn sample_index() -> Option<LoadedIndex> {
    let index = ExtensionIndex::parse(SAMPLE_INDEX).ok()?;
    Some(LoadedIndex {
        index,
        origin: IndexOrigin::Fetched,
        age: SAMPLE_INDEX_AGE,
    })
}

fn extensions(s: &mut State) {
    let mut settings = Settings::default();
    let Some(index) = sample_index() else { return };
    for (id, trusted) in [("docker", true), ("weather", false)] {
        let (Ok(id), Ok(commit)) = (id.parse(), SAMPLE_COMMIT.parse()) else {
            continue;
        };
        settings.extensions.push(ExtensionEntry {
            id,
            source: ExtensionSource::Pinned {
                url: "https://example.com/sample.git".into(),
                commit,
            },
            enabled: trusted,
            trusted: trusted.then(|| ExtensionFingerprint("sample".into())),
        });
    }
    let mut model = Preferences::sample(settings);
    model.sample_extensions(std::path::Path::new("sample"), index);
    show(s, false);
    s.home.navigate(Page::Settings);
    s.home.settings = Load::Ready(model);
}

fn sample_manifest() -> Option<ExtensionManifest> {
    serde_json::from_str(SAMPLE_MANIFEST).ok()
}

fn sample_extension(s: &mut State) {
    show(s, false);
    let Some(mut manifest) = sample_manifest() else {
        return;
    };
    if let Some(program) = &mut manifest.program {
        program.placement = Placement::App;
    }
    s.home.extensions.sample(manifest);
}

fn running_extension(s: &mut State) {
    sample_extension(s);
    let now = std::time::Instant::now();
    let toasts = &mut s.home.extension_toasts;
    toasts.show("Presence", Tone::Info, "Presence: paused", now);
    toasts.show("Presence", Tone::Error, SAMPLE_FAILURE, now);
}

fn extension_popover(s: &mut State) {
    sample_extension(s);
    if let Ok(root) = serde_json::from_str(SAMPLE_VIEW) {
        s.home.extensions.sample_view(root, None);
    }
}

fn extension_dock(s: &mut State, sample: &str, dock: Dock) {
    show(s, false);
    if let (Ok(mut manifest), Ok(root)) = (
        serde_json::from_str::<ExtensionManifest>(SAMPLE_SIDEBAR),
        serde_json::from_str(sample),
    ) {
        for view in &mut manifest.contributes.views {
            view.zone = dock.zone();
        }
        let home = &mut s.home;
        home.extensions.sample(manifest);
        home.extensions
            .sample_view(root, serde_json::from_str(SAMPLE_ROWS).ok().as_ref());
        home.editor
            .offer_extensions(home.extensions.dock_items(Dock::Utilities));
        home.show_extension_dock(dock);
        home.show_sidebar();
    }
}

fn extension_program(s: &mut State) {
    extensions(s);
    let (Some(manifest), Load::Ready(model)) = (sample_manifest(), &mut s.home.settings) else {
        return;
    };
    let Some(entry) = model.settings.extensions.first().cloned() else {
        return;
    };
    let folder = std::path::PathBuf::from("sample");
    let item = Inspected {
        entry,
        folder: folder.clone(),
        installed: Some(InstalledExtension { manifest, folder }),
        summary: ManifestSummary::default(),
        fingerprint: ExtensionFingerprint("sample".into()),
    };
    let running = Activity {
        place: Some("Local".into()),
        phase: Phase::Running,
    };
    let failed = Activity {
        place: Some("Forge".into()),
        phase: Phase::Failed {
            message: SAMPLE_FAILURE.into(),
            can_install: true,
        },
    };
    let status = ProgramStatus {
        problem: None,
        has_program: true,
        activities: vec![running, failed],
        log: ["connected", "subscribed to app events"]
            .map(str::to_owned)
            .into(),
        shortcuts: vec!["⌃⌥P · toggle".into()],
    };
    model.sample_program(item, status);
}

fn sample_settings(s: &mut State) {
    let mut settings = Settings::default();
    for (name, command) in [("files", "npx"), ("search", "uvx")] {
        let Ok(name) = name.parse() else { continue };
        settings.mcp.servers.push(McpServer {
            name,
            transport: McpTransport::Stdio {
                command: command.into(),
                args: vec!["sample-server".into()],
                env: Vec::new(),
            },
            state: McpServerState::Enabled,
        });
    }
    s.home.settings = Load::Ready(Preferences::sample(settings));
}

fn chat_tools(s: &mut State) {
    show(s, false);
    sample_settings(s);
    s.home.detail.close_context();
    s.home.detail.snapshot_tools();
}

fn subagent(id: u64, name: &str, harness: AgentPreset, kind: WorkerKind) -> Subagent {
    let now = std::time::SystemTime::now();
    let started = now - std::time::Duration::from_secs(125 * id);
    Subagent {
        chat: AgentRef {
            environment: EnvironmentName::new("main".into()),
            terminal: TerminalId(id),
        },
        place: None,
        session: Some(SessionId(id)),
        name: name.into(),
        harness: harness.display_name().into(),
        kind,
        status: match kind {
            WorkerKind::Running => "Working",
            WorkerKind::Waiting => "Waiting for an answer",
            WorkerKind::Done => "Idle",
            WorkerKind::Error => "The harness stopped",
        }
        .into(),
        model: match harness {
            AgentPreset::Codex => "GPT-5.5",
            _ => "Opus 5",
        }
        .into(),
        effort: Some(Effort::High),
        line: "The rotation races when two writers hold the same slot.".into(),
        since: Some(started),
        until: (kind == WorkerKind::Done).then(|| started + std::time::Duration::from_secs(95)),
        is_live: true,
        history: None,
    }
}

fn spawn_call(title: &str) -> AnswerPart {
    AnswerPart::Tool(ToolCall {
        id: None,
        name: AgentTool::Spawn.mcp_name(),
        kind: ToolKind::Subagent,
        summary: title.to_owned(),
        edits: Vec::new(),
    })
}

fn ran(summary: &str) -> AnswerPart {
    AnswerPart::Tool(ToolCall {
        id: None,
        name: "Bash".into(),
        kind: ToolKind::Shell,
        summary: summary.into(),
        edits: Vec::new(),
    })
}

pub(crate) fn subagents(s: &mut State, has_report: bool) {
    show(s, false);
    s.home.detail.close_context();
    let agents = vec![
        subagent(
            7,
            "Run the bus tests",
            AgentPreset::Codex,
            WorkerKind::Waiting,
        ),
        subagent(
            8,
            "Find why the rotation races",
            AgentPreset::ClaudeCode,
            WorkerKind::Done,
        ),
        subagent(
            9,
            "Port the theme tokens",
            AgentPreset::Codex,
            WorkerKind::Running,
        ),
    ];
    let ask = ChatAsk {
        chat: agents[0].chat.clone(),
        ask: ChatAskId(5),
        can_allow_always: true,
        kind: AskKind::Permission {
            tool: "Bash".into(),
            kind: ToolKind::Shell,
            summary: "cargo test -p krad-agents".into(),
            title: None,
            edit: None,
        },
    };
    let mut state = ChatState::new(AgentPreset::ClaudeCode);
    state.alive = true;
    state.model = Some("Claude Opus".into());
    state.effort = Some(Effort::High);
    state.permission_mode = Some(PermissionMode::Manual);
    state.queued = vec![
        Prompt::new("Leave the lease test for the end", Vec::new()),
        Prompt::new(LONG_NOTE, Vec::new()),
    ];
    let mut answer = ChatMessage::new(Speaker::Assistant, String::new());
    answer
        .parts
        .extend(["cargo test -p krad-store", LONG_SCRIPT].map(ran));
    answer.parts.push(AnswerPart::Text(agents[1].line.clone()));
    let talk = [
        ChatMessage::new(Speaker::User, "Find why the rotation races".into()),
        answer,
    ];
    let chat = SharedChat {
        state,
        asks: Vec::new(),
        tail: SharedPage {
            chat: agents[1].chat.clone(),
            from: 0,
            len: talk.len(),
            messages: talk.into_iter().collect(),
        },
    };
    if let Some(lead) = s.home.bridge.context_chat().cloned().filter(|_| has_report) {
        let mut lead = SharedChat::clone(&lead);
        let reports = [WorkerReport::new(
            agents[1].chat.terminal,
            &agents[1].name,
            format!("{} · {}", agents[1].harness, agents[1].model),
            WorkerOutcome::Finished,
            &format!(
                "{}\n\nGuard the slot with the writer's lease and retry once.",
                agents[1].line
            ),
        )];
        let mut talk: Vec<ChatMessage> = (0..lead.tail.messages.len())
            .map(|index| ChatMessage::clone(&lead.tail.messages[index]))
            .collect();
        if let Some(answer) = talk
            .iter_mut()
            .rfind(|message| message.speaker == Speaker::Assistant)
        {
            answer
                .parts
                .extend(agents.iter().map(|agent| spawn_call(&agent.name)));
        }
        lead.tail.messages = talk
            .into_iter()
            .chain([ChatMessage::new(
                Speaker::User,
                WorkerReport::notice(&reports),
            )])
            .collect();
        lead.tail.len += 1;
        s.home.bridge.snapshot_chat(&mut s.home.chat, lead);
    }
    s.home.bridge.snapshot_neighbor(chat);
    s.home.bridge.snapshot_subagents(agents, vec![ask]);
}

pub(crate) fn artifacts(s: &mut State) {
    show(s, false);
    s.home.detail.close_context();
    let saved: Vec<ArtifactInfo> = [(1, "Sales dashboard", 3), (2, "Login flow", 1)]
        .into_iter()
        .filter_map(|(id, title, latest)| {
            Some(ArtifactInfo {
                id: ArtifactId(id),
                title: title.parse().ok()?,
                latest: ArtifactVersion(latest),
            })
        })
        .collect();
    if let Some(lead) = s.home.bridge.context_chat().cloned() {
        let mut lead = SharedChat::clone(&lead);
        let mut answer = ChatMessage::new(Speaker::Assistant, "Both pages are ready.".into());
        for info in &saved {
            let id = ToolUseId::from(info.title.as_str());
            answer.parts.push(AnswerPart::Tool(ToolCall {
                id: Some(id.clone()),
                name: ArtifactTool::Create.name().into(),
                kind: ToolKind::Other,
                summary: String::new(),
                edits: Vec::new(),
            }));
            answer.tool_outputs.insert(
                id,
                ShownOutput {
                    text: SavedArtifact(info.clone()).to_string(),
                    failure: None,
                },
            );
        }
        answer.parts.push(AnswerPart::Text(answer.text.clone()));
        lead.tail.messages = [
            ChatMessage::new(Speaker::User, "Draw the sales and the login flow".into()),
            answer,
        ]
        .into_iter()
        .collect();
        lead.tail.len = 2;
        s.home.bridge.snapshot_chat(&mut s.home.chat, lead);
    }
    let chat = s.home.selected_chat_key();
    s.home.artifacts.snapshot(chat, saved);
    s.home.detail.snapshot_side(SideTab::Artifacts, false);
}

fn chat_images(s: &mut State) {
    show(s, false);
    let images = ["assets/banner.png", "packaging/icon/krad-ade-logo.png"].map(|path| ChatImage {
        path: path.into(),
        format: ImageFormat::Png,
    });
    if let Some(lead) = s.home.bridge.context_chat().cloned() {
        let mut lead = SharedChat::clone(&lead);
        let mut asked = ChatMessage::new(
            Speaker::User,
            "Compare [Image #1: image.png] with [Image #2: logo.png] and tell me what changed"
                .into(),
        );
        asked.mentions = images.iter().cloned().map(Mention::Image).collect();
        lead.tail.messages = [asked].into_iter().collect();
        lead.tail.len = 1;
        s.home.bridge.snapshot_chat(&mut s.home.chat, lead);
    }
    let [banner, logo] = images;
    s.home.chat.restore_draft("Make this".into());
    s.home.bridge.snapshot_images(
        &mut s.home.chat,
        vec![("image.png", banner), ("logo.png", logo)],
    );
}

fn answer_images(s: &mut State) {
    show(s, false);
    s.home.chat.folder = std::env::current_dir().ok();
    if let Some(lead) = s.home.bridge.context_chat().cloned() {
        let mut lead = SharedChat::clone(&lead);
        lead.tail.messages = [
            ChatMessage::new(Speaker::User, "Draw the logo".into()),
            ChatMessage::new(
                Speaker::Assistant,
                "Both are ready:\n\n- **Banner:** `assets/banner.png`\n- **Logo:** `packaging/icon/krad-ade-logo.png`\n- **Wallpaper:** `/Library/Desktop Pictures/one two.jpeg`".into(),
            ),
        ]
        .into_iter()
        .collect();
        lead.tail.len = 2;
        s.home.bridge.snapshot_chat(&mut s.home.chat, lead);
    }
}

fn preferences(s: &mut State, page: SettingsPage) {
    show(s, false);
    sample_settings(s);
    s.home.show_settings(page);
    if let Some(model) = s.home.settings_mut() {
        model.show(page);
    }
}

fn changes(s: &mut State, view: FileView) {
    side(s, SideTab::Changes, false);
    s.home.detail.snapshot_changes(view);
}

fn side(s: &mut State, tab: SideTab, adding: bool) {
    show(s, false);
    s.home.detail.snapshot_side(tab, adding);
}

// Fixed example output keeps the screenshot independent of edits to the live view.
const EXAMPLE: &str = r"/// Devuelve la fracción de la ventana utilizada por el chat.
/// Si el modelo no comunica su capacidad, no se muestra porcentaje.
fn porcentaje(usados: u64, capacidad: u64) -> Option<f64> {
    if capacidad == 0 {
        return None;
    }
    let tokens = usados.min(capacidad);
    Some(100.0 * tokens as f64 / capacidad as f64)
}

#[test]
fn ventana_parcial() {
    assert_eq!(porcentaje(320, 4000), Some(8.0));
    assert_eq!(porcentaje(1, 0), None);
}";

fn pane(id: TerminalId, title: &str, kind: NodeKind) -> Pane {
    Pane {
        id,
        title: title.into(),
        kind,
        cloud: false,
        lines: std::sync::Arc::default(),
        file: None,
        transcript: None,
        extension: None,
        text_scale: krad_domain::TextScale::default(),
    }
}

fn show(s: &mut State, raw: bool) {
    let home = &mut s.home;
    let id = TerminalId(1);
    let session = Session {
        title: "Contexto".into(),
        last_chat: Some(id),
        id: Some(SessionId(1)),
        panes: vec![
            pane(id, "Inspeccionar contexto", NodeKind::Chat),
            pane(TerminalId(2), "zsh", NodeKind::Terminal),
            pane(TerminalId(3), "cargo watch", NodeKind::Terminal),
        ],
        ..Session::default()
    };
    home.show_snapshot(Profile {
        environments: vec![Environment {
            local: true,
            id: "main".into(),
            name: "Krad".into(),
            host: "this Mac".into(),
            groups: vec![Group {
                name: "Proyecto".into(),
                root: SAMPLE_ROOT.into(),
                sessions: vec![session],
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });

    let Some(key) = home.selected_chat_key() else {
        return;
    };
    let mut state = ChatState::new(AgentPreset::ClaudeCode);
    let sources: Vec<_> = [
        ("System prompt", 74),
        ("System tools", 118),
        ("Memory files", 46),
        ("Skills", 31),
    ]
    .into_iter()
    .map(|(name, tokens)| ContextSource {
        name: name.into(),
        tokens,
        origin: ContextOrigin::Harness,
    })
    .collect();
    for n in [12, 42, 75, 140, 160, 240, 320] {
        state.context = ChatContext {
            tokens: Some(n),
            window: Some(4_000),
            sources: sources.clone(),
        };
        home.chat.context.record(&state.context);
    }
    let user = ChatMessage::new(
        Speaker::User,
        "¿Dónde se calcula el porcentaje de contexto?".into(),
    );
    let mut answer = ChatMessage::new(
        Speaker::Assistant,
        "Se calcula dividiendo los tokens utilizados entre la capacidad de la ventana.".into(),
    );
    answer.parts = vec![
        AnswerPart::Tool(ToolCall {
            id: Some(ToolUseId::from("read")),
            name: "Read".into(),
            kind: ToolKind::Read,
            summary: "src/ejemplo.rs".into(),
            edits: vec![],
        }),
        AnswerPart::Text(answer.text.clone()),
    ];
    answer.tool_outputs.insert(
        ToolUseId::from("read"),
        ShownOutput {
            text: EXAMPLE.into(),
            failure: None,
        },
    );
    let chat = SharedChat {
        state,
        asks: Vec::new(),
        tail: SharedPage {
            chat: key,
            from: 0,
            len: 2,
            messages: [user, answer].into_iter().collect(),
        },
    };
    home.detail.snapshot_context(&chat, raw);
    home.bridge.snapshot_chat(&mut home.chat, chat);
}

#[test]
fn selecting_a_category_shows_its_own_text_in_the_same_chat() {
    use crate::test_support::press;
    let mut state = State::default();
    show(&mut state, false);
    let mut rt = rune::Runtime::new(state, crate::view, crate::WINDOW, rune::Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "context-tile-2");
    rt.settle_all();
    assert!(rt.find("raw-text-3").is_some());
    assert!(rt.find("raw-text-0").is_none());
    press(&mut rt, "Close raw context");
    rt.settle_all();
    press(&mut rt, "context-category-0");
    rt.settle_all();
    assert!(rt.find("raw-text-0").is_some());
    assert!(rt.find("raw-text-3").is_none());
    assert!(rt.find("session-chat").is_some());
}
