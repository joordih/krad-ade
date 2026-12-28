use std::collections::BTreeMap;
use std::path::PathBuf;

use super::super::{
    AgentSubscription, CloseOrder, CloseTarget, FilePosition, PromptRequest, RecallView, Request,
    VariantsRequest,
};
use crate::agents_api::code::{CodeRequest, CodeTool};
use crate::{
    AgentPreset, AgentStatus, ArtifactChange, ArtifactFileMap, ArtifactId, ArtifactVersion,
    CommandOrigin, InvalidArtifact, PromptForm, PromptItem, Switch, TargetKind, VariantSpec,
    WhenNobody, WhenWorking, WinnerOutcome, WorktreeFate, ARTIFACT_ENTRY,
};

const TERMINAL: u64 = 4;
const WORKER: u64 = 12;
const SESSION: u64 = 5;
const RUN: u64 = 4;
const KRADDIE: &str = "owl";
const AUTOMATION: &str = "owl/Docs";
const TASK: &str = "Fix the login redirect. Done when the tests pass";

pub(super) fn all() -> Vec<Request> {
    [
        agents(),
        workspace(),
        kraddies(),
        artifacts().unwrap_or_default(),
        integration(),
    ]
    .concat()
}

fn artifacts() -> Result<Vec<Request>, InvalidArtifact> {
    let page = |text: &str| -> Result<ArtifactFileMap, InvalidArtifact> {
        Ok(BTreeMap::from([(ARTIFACT_ENTRY.parse()?, text.to_owned())]))
    };
    Ok(vec![
        Request::CreateArtifact {
            title: "Sales".parse()?,
            files: page("<h1>Sales</h1>")?.try_into()?,
        },
        Request::UpdateArtifact(ArtifactChange {
            artifact: ArtifactId::FIRST,
            title: None,
            files: page("<h1>Sales by month</h1>")?,
            remove: Vec::new(),
        }),
        Request::ReadArtifact {
            artifact: ArtifactId::FIRST,
            version: Some(ArtifactVersion::FIRST),
        },
    ])
}

fn agents() -> Vec<Request> {
    vec![
        Request::Hello,
        Request::Describe { name: None },
        Request::Resolve {
            kinds: vec![TargetKind::Terminal],
            queries: vec!["Codex · 7".to_owned(), "@2".to_owned()],
        },
        Request::Complete {
            kinds: vec![TargetKind::Terminal, TargetKind::Session],
            prefix: "Do".to_owned(),
        },
        Request::AppCommands,
        Request::Do {
            command: "view.toggle_sidebar".to_owned(),
            origin: CommandOrigin::Cli,
        },
        Request::Prompt(PromptRequest {
            title: "Deploy to staging?".to_owned(),
            detail: None,
            form: PromptForm::Choice {
                items: vec![
                    PromptItem::new("yes", "Deploy"),
                    PromptItem::new("no", "Not now"),
                ],
                allow_other: false,
            },
            timeout_secs: 300,
            when_nobody: WhenNobody::Wait,
        }),
        Request::List,
        Request::ListAll,
        Request::SubscribeAgents(AgentSubscription::default()),
        Request::Wait {
            target: TERMINAL,
            timeout_secs: 600,
        },
        Request::Read {
            target: TERMINAL,
            lines: 40,
        },
        Request::Send {
            to: WORKER,
            body: "Add a test for the empty case".to_owned(),
        },
        Request::Check { wait_secs: None },
        Request::Spawn {
            agent: Some(AgentPreset::Codex),
            worktree: Some("fix-login".to_owned()),
            title: Some("Fix the login".to_owned()),
            task: TASK.to_owned(),
            model: None,
        },
        Request::Close(CloseOrder {
            target: CloseTarget::Agent(WORKER),
            when_working: WhenWorking::Refuse,
            worktree: WorktreeFate::Keep,
        }),
        Request::Elsewhere {
            environment: "build-server".to_owned(),
            request: Box::new(Request::Read {
                target: WORKER,
                lines: 40,
            }),
        },
        Request::ProposeMove {
            runner: Some("forge".to_owned()),
            task: Some(TASK.to_owned()),
        },
    ]
}

fn workspace() -> Vec<Request> {
    vec![
        Request::Sessions,
        Request::CreateSession {
            name: Some("Docs".to_owned()),
            group: None,
        },
        Request::CloseSession { session: SESSION },
        Request::CreateWorktree {
            name: "fix-login".to_owned(),
        },
        Request::OpenFile {
            path: PathBuf::from("src/main.rs"),
            position: Some(FilePosition {
                line: 12,
                column: Some(5),
            }),
        },
        Request::Changes { session: None },
        Request::RunVariants(VariantsRequest {
            prompt: "Fix the flaky upload test".to_owned(),
            variants: vec![
                VariantSpec::new(AgentPreset::Codex, None, None),
                VariantSpec::new(AgentPreset::ClaudeCode, None, Some("Keep the diff small")),
            ],
            test: Some("cargo test".to_owned()),
            group: None,
        }),
        Request::Variants { run: Some(RUN) },
        Request::PickVariant {
            run: RUN,
            variant: 1,
            outcome: WinnerOutcome::KeepWorktree,
            confirmed: true,
        },
    ]
}

fn kraddies() -> Vec<Request> {
    vec![
        Request::Kraddies,
        Request::RunKraddie {
            name: KRADDIE.to_owned(),
            prompt: None,
        },
        Request::Automations,
        Request::RunAutomation {
            name: AUTOMATION.to_owned(),
            prompt: Some("Only the API folder".to_owned()),
        },
        Request::SwitchAutomation {
            name: AUTOMATION.to_owned(),
            switch: Switch::Off,
        },
        Request::RememberKraddie {
            name: KRADDIE.to_owned(),
            text: "CI uses runner 7".to_owned(),
        },
        Request::KraddieMemory {
            name: KRADDIE.to_owned(),
        },
        Request::KraddieRecall {
            name: KRADDIE.to_owned(),
            view: RecallView::Show,
        },
        Request::NewKraddieChat {
            name: KRADDIE.to_owned(),
        },
        Request::ShareKraddieMemory {
            reader: KRADDIE.to_owned(),
            from: "fox".to_owned(),
            switch: Switch::On,
        },
        Request::MemorySearch {
            query: "staging".to_owned(),
            limit: Some(8),
        },
        Request::MemoryRead {
            id: "kraddie/fox/keepsake/2".to_owned(),
        },
    ]
}

fn integration() -> Vec<Request> {
    vec![
        Request::Hook {
            harness: AgentPreset::ClaudeCode,
            event: "Stop".to_owned(),
            tool: None,
            detail: None,
            resume: None,
            mode: None,
        },
        Request::Status(AgentStatus::default()),
        Request::Ask {
            tool: "Bash".to_owned(),
            input: serde_json::json!({ "command": "ls" }),
            suggestions: Vec::new(),
            call: None,
        },
        Request::Code(CodeRequest {
            tool: CodeTool::Diagnostics,
            path: "src/main.rs".to_owned(),
            position: None,
            new_name: None,
        }),
        Request::Askpass {
            prompt: "Password for 'https://example.com': ".to_owned(),
        },
        Request::Tools,
        Request::ExtensionTool {
            name: "docker.containers".to_owned(),
            arguments: serde_json::json!({}),
        },
    ]
}
