use super::*;
use krad_domain::{
    AcpLinkUrl, AcpPermissionOption, AcpPermissionOptionId, AnswerPart, FileEdit, ShownOutput,
    Speaker, ToolCall, ToolKind, ToolUseId,
};
use rune::{Key, KeyEvent, Mods};

fn request(kind: AskKind, can_allow_always: bool) -> ChatAsk {
    ChatAsk {
        chat: krad_protocol::AgentRef {
            environment: krad_domain::EnvironmentName::new("local".into()),
            terminal: krad_domain::TerminalId(7),
        },
        ask: krad_protocol::ChatAskId(5),
        kind,
        can_allow_always,
    }
}

#[test]
fn permission_commands_respect_allow_always_capability() {
    let kind = AskKind::Permission {
        tool: "Bash".into(),
        kind: ToolKind::Shell,
        summary: "cargo test".into(),
        title: None,
        edit: None,
    };
    let with_always = request(kind.clone(), true);
    let commands = permission_commands(&with_always);
    assert_eq!(commands.len(), 3);
    for ((name, command), (expected_name, answer)) in commands.into_iter().zip([
        ("Allow once", AskAnswer::Allow),
        ("Always", AskAnswer::AllowAlways),
        (
            "Deny",
            AskAnswer::Deny {
                message: "The user declined this".into(),
            },
        ),
    ]) {
        assert_eq!(name, expected_name);
        let expected = ChatCommand::AnswerAsk {
            chat: with_always.chat.clone(),
            ask: with_always.ask,
            answer,
        };
        assert_eq!(command, expected);
        assert!(valid_answer(&with_always, &command));
    }

    let one_shot = request(kind, false);
    let commands = permission_commands(&one_shot);
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0].0, "Allow once");
    assert_eq!(commands[1].0, "Deny");
    assert!(!valid_answer(
        &one_shot,
        &ChatCommand::AnswerAsk {
            chat: one_shot.chat.clone(),
            ask: one_shot.ask,
            answer: AskAnswer::AllowAlways,
        }
    ));

    assert_eq!(
        permission_commands(&request(
            AskKind::Plan {
                plan: "Plan".into()
            },
            true
        )),
        vec![]
    );
}

fn link(url: &str) -> AcpLinkUrl {
    url.parse()
        .unwrap_or_else(|error| unreachable!("a safe link: {error}"))
}

#[test]
fn a_link_request_shows_its_host_and_url_as_text_with_open_and_decline() {
    const URL: &str = "https://login.example.test/connect?token=secret-token";
    let ask = request(
        AskKind::Url {
            agent: "Claude Code".into(),
            message: "Authorize access to your account".into(),
            url: link(URL),
        },
        false,
    );
    let commands = permission_commands(&ask);
    assert_eq!(
        commands.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        ["Open link", "Decline"]
    );
    for (name, command) in &commands {
        assert!(valid_answer(&ask, command), "{name}");
    }
    assert_eq!(
        commands[0].1,
        ChatCommand::AnswerAsk {
            chat: ask.chat.clone(),
            ask: ask.ask,
            answer: AskAnswer::Allow,
        }
    );
    assert!(matches!(
        &commands[1].1,
        ChatCommand::AnswerAsk {
            answer: AskAnswer::Deny { .. },
            ..
        }
    ));
    let mut rt = rune::Runtime::new(
        State::default(),
        |s, _| {
            let ask = request(
                AskKind::Url {
                    agent: "Claude Code".into(),
                    message: "Authorize access to your account".into(),
                    url: link(URL),
                },
                false,
            );
            view(&s.home.chat, &[], true, None, std::slice::from_ref(&ask))
        },
        (760., 640.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("chat-ask-5-Open link").is_some());
    assert!(rt.find("chat-ask-5-Decline").is_some());
    let shown = rt.a11y_json();
    assert!(shown.contains("Claude Code"), "{shown}");
    assert!(
        shown.contains("Authorize access to your account"),
        "{shown}"
    );
    assert!(shown.contains("Host: login.example.test"), "{shown}");
    assert!(shown.contains(URL), "{shown}");
    assert!(!shown.contains("\"role\":\"link\""), "{shown}");
}

#[test]
fn a_link_that_cannot_open_leaves_the_ask_waiting_without_showing_the_url() {
    let mut state = State::default();
    let url = "file:///secret/token";
    let answered = std::cell::Cell::new(false);
    let opened = open_link(&mut state, url, &mut rune::Tx::default(), |_| {
        answered.set(true);
    });
    assert!(!opened);
    assert!(!answered.get());
}

#[test]
fn first_permission_replaces_the_composer_but_keeps_its_draft() {
    let mut state = State::default();
    state.home.chat.draft.replace_text("Not yet sent");
    let mut rt = rune::Runtime::new(
        state,
        |s, _| {
            let ask = request(
                AskKind::Permission {
                    tool: "Read".into(),
                    kind: ToolKind::Read,
                    summary: "Cargo.toml".into(),
                    title: None,
                    edit: None,
                },
                true,
            );
            view(&s.home.chat, &[], true, None, &[ask])
        },
        (640., 500.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("composer-face").is_some());
    assert!(rt.find("chat-ask-5-Allow once").is_some());
    assert!(rt.find("chat-ask-5-Always").is_some());
    assert!(rt.find("chat-ask-5-Deny").is_some());
    assert!(rt.find("chat-send").is_none());
    assert_eq!(rt.state.home.chat.draft.text, "Not yet sent");
}

#[test]
fn acp_permissions_reject_ambiguous_options_and_respect_allow_always() {
    let option = |id: &str, kind| AcpPermissionOption {
        id: AcpPermissionOptionId(id.into()),
        name: id.into(),
        kind,
    };
    let kind = AskKind::AcpPermission {
        tool: ToolCall {
            id: None,
            name: "Read".into(),
            kind: ToolKind::Read,
            summary: "Cargo.toml".into(),
            edits: vec![],
        },
        options: vec![
            option("always", AcpPermissionKind::AllowAlways),
            option("shared", AcpPermissionKind::AllowOnce),
            option("shared", AcpPermissionKind::RejectAlways),
            option("no", AcpPermissionKind::RejectOnce),
        ],
    };
    let with_always = request(kind.clone(), true);
    assert_eq!(
        permission_commands(&with_always),
        vec![
            (
                "Always",
                ChatCommand::AnswerAsk {
                    chat: with_always.chat.clone(),
                    ask: with_always.ask,
                    answer: AskAnswer::Chosen(AcpPermissionOptionId("always".into()))
                }
            ),
            (
                "Deny",
                ChatCommand::AnswerAsk {
                    chat: with_always.chat.clone(),
                    ask: with_always.ask,
                    answer: AskAnswer::Chosen(AcpPermissionOptionId("no".into()))
                }
            )
        ]
    );
    let without_always = request(kind, false);
    assert_eq!(
        permission_commands(&without_always),
        vec![(
            "Deny",
            ChatCommand::AnswerAsk {
                chat: without_always.chat.clone(),
                ask: without_always.ask,
                answer: AskAnswer::Chosen(AcpPermissionOptionId("no".into()))
            }
        )]
    );
}

fn repeated_options() -> ChatAsk {
    let option = |id: &str, name: &str, kind| AcpPermissionOption {
        id: AcpPermissionOptionId(id.into()),
        name: name.into(),
        kind,
    };
    let kind = AskKind::AcpPermission {
        tool: ToolCall {
            id: None,
            name: "Shell".into(),
            kind: ToolKind::Shell,
            summary: "cargo test".into(),
            edits: vec![],
        },
        options: vec![
            option(
                "all",
                "Always allow every command",
                AcpPermissionKind::AllowAlways,
            ),
            option(
                "cargo",
                "Always allow cargo",
                AcpPermissionKind::AllowAlways,
            ),
            option("once", "Allow", AcpPermissionKind::AllowOnce),
        ],
    };
    request(kind, true)
}

#[test]
fn every_option_of_an_acp_permission_is_offered_by_the_name_the_agent_gives_it() {
    let mut rt = rune::Runtime::new(
        State::default(),
        |s, _| {
            view_with_meta(
                &s.home.chat,
                &[],
                false,
                None,
                &[repeated_options()],
                &Meta::default(),
            )
        },
        (420., 500.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    for index in 0..4 {
        let (bounds, _) = rt
            .presented(&format!("chat-ask-5-option-{index}"))
            .unwrap_or_else(|| unreachable!("option {index} is not shown"));
        assert!(
            bounds[0] >= 0. && bounds[0] + bounds[2] <= 420.,
            "{bounds:?}"
        );
    }
    assert!(rt.find("chat-ask-5-option-4").is_none());
}

#[test]
fn repeated_options_and_leaving_without_one_are_valid_answers() {
    let ask = repeated_options();
    let answered = |answer| {
        valid_answer(
            &ask,
            &ChatCommand::AnswerAsk {
                chat: ask.chat.clone(),
                ask: ask.ask,
                answer,
            },
        )
    };
    for id in ["all", "cargo", "once"] {
        assert!(answered(AskAnswer::Chosen(AcpPermissionOptionId(
            id.into()
        ))));
    }
    assert!(!answered(AskAnswer::Chosen(AcpPermissionOptionId(
        "other".into()
    ))));
    assert!(answered(AskAnswer::Deny {
        message: "The user declined this".into()
    }));
}

#[test]
fn tools_can_be_inspected_while_busy_without_sending_the_draft() {
    use crate::test_support::press;
    use rune::{Env, Runtime};
    let mut state = State::default();
    state.home.chat.draft.replace_text("Next message");
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let user = ChatMessage::new(Speaker::User, "Review the change".into());
            let mut answer = ChatMessage::new(Speaker::Assistant, "Looking into it.".into());
            answer.parts.push(AnswerPart::Tool(ToolCall {
                id: None,
                name: "Read".into(),
                kind: ToolKind::Read,
                summary: "Cargo.toml".into(),
                edits: Vec::new(),
            }));
            answer.running = true;
            view(&s.home.chat, &[user, answer], true, None, &[])
        },
        (700., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("chat-working").is_some());
    press(&mut rt, "chat-tool-1-0");
    assert!(rt.state.home.chat.expanded.contains(&(1, 0)));
    assert!(rt.find("chat-send").is_none());
    press(&mut rt, "chat-stop");
    assert_eq!(rt.state.home.chat.draft.text, "Next message");
    assert!(!rt.state.home.chat.pending);
    press(&mut rt, "chat-tool-1-0");
    assert!(!rt.state.home.chat.expanded.contains(&(1, 0)));
}

fn sample_tool_message() -> ChatMessage {
    let mut message = ChatMessage::new(Speaker::Assistant, "Done.".into());
    message.parts = vec![
        AnswerPart::Tool(ToolCall {
            id: None,
            name: "Read".into(),
            kind: ToolKind::Read,
            summary: "runtime/src/session.rs".into(),
            edits: Vec::new(),
        }),
        AnswerPart::Tool(ToolCall {
            id: Some(ToolUseId::from("t2")),
            name: "Grep".into(),
            kind: ToolKind::Search,
            summary: "cx.notify".into(),
            edits: Vec::new(),
        }),
        AnswerPart::Tool(ToolCall {
            id: None,
            name: "Read".into(),
            kind: ToolKind::Read,
            summary: "krad-ui/src/sidebar.rs".into(),
            edits: Vec::new(),
        }),
        AnswerPart::Tool(ToolCall {
            id: None,
            name: "Edit".into(),
            kind: ToolKind::Edit,
            summary: "runtime/src/bus.rs".into(),
            edits: vec![FileEdit {
                path: "runtime/src/bus.rs".into(),
                lines: krad_domain::line_diff("old", "new"),
            }],
        }),
        AnswerPart::Text("Done.".into()),
    ];
    message.tool_outputs.insert(
        ToolUseId::from("t2"),
        ShownOutput {
            text: "38 matches".into(),
            failure: None,
        },
    );
    message
}

#[test]
fn consecutive_tools_group_into_summary_and_expand_individual_outputs() {
    use crate::test_support::press;
    use rune::{Env, Runtime};

    let sample = sample_tool_message();
    let calls: Vec<(usize, &ToolCall)> = sample
        .parts
        .iter()
        .enumerate()
        .filter_map(|(i, part)| match part {
            AnswerPart::Tool(call) => Some((i, call)),
            _ => None,
        })
        .collect();
    assert_eq!(tool_group_summary(&calls), "Explored 3 files, edited 1");
    assert_eq!(tool_group_summary(&calls[..1]), "Read");
    let shell_a = ToolCall {
        id: None,
        name: "Bash".into(),
        kind: ToolKind::Shell,
        summary: "cargo check".into(),
        edits: Vec::new(),
    };
    let shell_b = ToolCall {
        id: None,
        name: "Bash".into(),
        kind: ToolKind::Shell,
        summary: "cargo test".into(),
        edits: Vec::new(),
    };
    assert_eq!(
        tool_group_summary(&[(0, &shell_a), (1, &shell_b)]),
        "Ran 2 tools"
    );

    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let message = sample_tool_message();
            view(
                &s.home.chat,
                std::slice::from_ref(&message),
                false,
                None,
                &[],
            )
        },
        (700., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("chat-tool-step-0-1").is_none());
    press(&mut rt, "chat-tool-0-0");
    assert!(rt.state.home.chat.expanded.contains(&(0, 0)));
    press(&mut rt, "chat-tool-step-0-1");
    assert!(rt.state.home.chat.expanded_outputs.contains(&(0, 1)));
    press(&mut rt, "chat-tool-step-0-1");
    assert!(!rt.state.home.chat.expanded_outputs.contains(&(0, 1)));
    press(&mut rt, "chat-tool-0-0");
    rt.frame(0.);
    assert!(rt.find("chat-tool-step-0-1").is_none());
    rt.set_system_reduced_motion(false);
    press(&mut rt, "chat-tool-0-0");
    for _ in 0..24 {
        rt.frame(1. / 60.);
    }
    assert!(rt.find("chat-tool-step-0-1").is_some());
    press(&mut rt, "chat-tool-0-0");
    for _ in 0..24 {
        rt.frame(1. / 60.);
    }
    assert!(rt.find("chat-tool-step-0-1").is_none());
}

#[test]
fn inline_code_parses_backticks_and_copy_sets_feedback() {
    use crate::test_support::press;
    use rune::{Env, Runtime};

    let inline = crate::ui::markdown::Inline::parse("Call `cx.notify` instead", 13.);
    let (display, spans) = (inline.text, inline.spans);
    assert_eq!(display, "Call cx.notify instead");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start, 5);
    assert_eq!(spans[0].end, 14);
    assert!(spans[0].mono);

    let open = crate::ui::markdown::Inline::parse("Unclosed `code or\nmultiline `span", 13.);
    let (plain, no_spans) = (open.text, open.spans);
    assert_eq!(plain, "Unclosed `code or\nmultiline `span");
    assert_eq!(no_spans.len(), 0);

    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let message = ChatMessage::new(Speaker::Assistant, "Check `cx.notify` now.".into());
            view(
                &s.home.chat,
                std::slice::from_ref(&message),
                false,
                None,
                &[],
            )
        },
        (700., 500.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(!rt
        .state
        .home
        .chat
        .is_copied(crate::features::chat::ReplyId::Live(0)));
    press(&mut rt, "copy-reply-0");
    assert!(rt
        .state
        .home
        .chat
        .is_copied(crate::features::chat::ReplyId::Live(0)));
    assert!(!rt
        .state
        .home
        .chat
        .is_copied(crate::features::chat::ReplyId::Live(1)));
}

fn sample_workers() -> [WorkerInfo; 4] {
    [
        WorkerInfo {
            target: WorkerTarget {
                session: krad_domain::SessionId(0),
                chat: krad_protocol::AgentRef {
                    environment: krad_domain::EnvironmentName::new("main".into()),
                    terminal: krad_domain::TerminalId(0),
                },
            },
            name: "theme tokens".into(),
            status: "Editing theme.rs".into(),
            harness: "codex".into(),
            kind: WorkerKind::Running,
        },
        WorkerInfo {
            target: WorkerTarget {
                session: krad_domain::SessionId(1),
                chat: krad_protocol::AgentRef {
                    environment: krad_domain::EnvironmentName::new("main".into()),
                    terminal: krad_domain::TerminalId(1),
                },
            },
            name: "bus".into(),
            status: "Waiting for permission".into(),
            harness: "claude".into(),
            kind: WorkerKind::Waiting,
        },
        WorkerInfo {
            target: WorkerTarget {
                session: krad_domain::SessionId(2),
                chat: krad_protocol::AgentRef {
                    environment: krad_domain::EnvironmentName::new("main".into()),
                    terminal: krad_domain::TerminalId(2),
                },
            },
            name: "session list".into(),
            status: "Done".into(),
            harness: "claude".into(),
            kind: WorkerKind::Done,
        },
        WorkerInfo {
            target: WorkerTarget {
                session: krad_domain::SessionId(3),
                chat: krad_protocol::AgentRef {
                    environment: krad_domain::EnvironmentName::new("main".into()),
                    terminal: krad_domain::TerminalId(3),
                },
            },
            name: "build".into(),
            status: "Failed".into(),
            harness: "claude".into(),
            kind: WorkerKind::Error,
        },
    ]
}

#[test]
fn workers_strip_and_composer_pickers_record_actions() {
    use crate::test_support::press;
    use rune::{Env, Runtime};

    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let workers = sample_workers();
            let (Some(opus), Some(sonnet)) = (ModelId::parse("opus"), ModelId::parse("sonnet"))
            else {
                return el();
            };
            let models = [
                ModelChoice {
                    provider: "anthropic".into(),
                    name: "Claude Opus".into(),
                    id: opus,
                    context: "200k".into(),
                },
                ModelChoice {
                    provider: "anthropic".into(),
                    name: "Claude Sonnet".into(),
                    id: sonnet,
                    context: "1M".into(),
                },
            ];
            let meta = Meta {
                harness: Some(krad_domain::AgentPreset::ClaudeCode),
                model_id: Some(&models[1].id),
                model_label: "Claude Opus",
                models: &models,
                effort: Some(Effort::High),
                permission_mode: Some(PermissionMode::AcceptEdits),
                workers: &workers,
                can_attach: true,
                ..Meta::default()
            };
            view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
        },
        (800., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);

    assert!(rt.find("chat-workers").is_some());
    for (index, worker) in sample_workers().iter().enumerate() {
        let is_active = matches!(worker.kind, WorkerKind::Running | WorkerKind::Waiting);
        let row = format!("chat-worker-{index}");
        assert_eq!(rt.find(&row).is_some(), is_active, "{row}");
    }

    press(&mut rt, "chat-model");
    assert!(rt.find("chat-model-picker").is_some());
    assert_eq!(
        rt.state.home.chat.picker,
        Some(crate::features::chat::Picker::Model(1))
    );
    press(&mut rt, "chat-model-option-1");
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("sonnet").map(ComposerAction::SetModel)
    );
    assert!(rt.state.home.chat.picker.is_none());

    press(&mut rt, "chat-attach");
    assert!(rt.file_dialog_multiple());
    assert!(rt.resolve_file_dialog_files(None).is_ok());
    rt.frame(0.);
    assert_eq!(rt.state.home.chat.take_action(), None);

    press(&mut rt, "chat-effort");
    assert!(rt.find("chat-effort-picker").is_some());
    press(&mut rt, "chat-effort-option-0");
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetEffort(Effort::Low))
    );

    press(&mut rt, "chat-mode");
    assert!(rt.find("chat-mode-picker").is_some());
    press(&mut rt, "chat-mode-option-2");
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetPermissionMode(PermissionMode::Plan))
    );
}

fn agent_modes() -> &'static krad_domain::AcpModes {
    static MODES: std::sync::LazyLock<krad_domain::AcpModes> = std::sync::LazyLock::new(|| {
        let mode = |id: &str, name: &str| krad_domain::AcpMode {
            id: krad_domain::AcpModeId(id.to_owned()),
            name: name.to_owned(),
            description: None,
        };
        krad_domain::AcpModes {
            current: krad_domain::AcpModeId("default".to_owned()),
            available: vec![mode("default", "Default"), mode("research", "Research")],
        }
    });
    &MODES
}

#[test]
fn the_mode_picker_of_an_acp_chat_offers_the_modes_of_its_agent() {
    let mut rt = rune::Runtime::new(
        State::default(),
        |s, _| {
            let meta = Meta {
                agent_modes: Some(agent_modes()),
                ..Meta::default()
            };
            view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
        },
        (420., 400.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    crate::test_support::press(&mut rt, "chat-mode");
    rt.frame(0.);
    assert!(rt.find("chat-mode-option-1").is_some());
    assert!(rt.find("chat-mode-option-2").is_none());
    crate::test_support::press(&mut rt, "chat-mode-option-1");
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetAgentMode(krad_domain::AcpModeId(
            "research".to_owned()
        )))
    );
}

#[test]
fn multiline_input_is_preserved_when_not_connected() {
    let mut rt = rune::Runtime::new(
        State::default(),
        |s, _| view(&s.home.chat, &[], false, None, &[]),
        (420., 400.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    crate::test_support::press(&mut rt, DRAFT);
    for (key, shift) in [
        (Key::Text("One".into()), false),
        (Key::Enter, true),
        (Key::Text("Two".into()), false),
        (Key::Enter, false),
    ] {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        });
        rt.frame(0.);
    }
    assert_eq!(rt.state.home.chat.draft.text, "One\nTwo");
    assert!(!rt.state.home.chat.pending);
}

#[test]
fn permission_titles_describe_the_requested_action() {
    let shell = request(
        AskKind::Permission {
            tool: "Bash".into(),
            kind: ToolKind::Shell,
            summary: "cargo test -p krad-runtime".into(),
            title: None,
            edit: None,
        },
        true,
    );
    assert_eq!(
        permission::request_title(&shell),
        "Bash wants to run a command"
    );
    let edit = request(
        AskKind::Permission {
            tool: "Edit".into(),
            kind: ToolKind::Edit,
            summary: "runtime/src/bus.rs".into(),
            title: None,
            edit: Some(FileEdit {
                path: "runtime/src/bus.rs".into(),
                lines: Vec::new(),
            }),
        },
        true,
    );
    assert_eq!(
        permission::request_title(&edit),
        "Edit wants to edit runtime/src/bus.rs"
    );
}

#[test]
fn only_a_confirmed_submission_clears_the_draft() {
    let mut m = Model::default();
    assert!(!m.can_send(false));
    m.draft.replace_text("Review the change");
    assert!(!m.can_send(true));
    assert!(m.can_send(false));
    m.pending = true;
    assert!(!m.can_send(false));
    m.submission_finished(false);
    assert_eq!(m.draft.text, "Review the change");
    m.pending = true;
    m.submission_finished(true);
    assert_eq!(m.draft.text, "");
    m.draft.replace_text("Another request");
    m.submission_finished(true);
    assert_eq!(m.draft.text, "Another request");
}

#[test]
fn composer_shows_only_controls_backed_by_chat_data() {
    use crate::test_support::press;
    use rune::{Env, Runtime};

    let mut bare = Runtime::new(
        State::default(),
        |s, _| view(&s.home.chat, &[], false, None, &[]),
        (800., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    bare.frame(0.);
    for key in [
        "chat-attach",
        "chat-harness",
        "chat-model",
        "chat-effort",
        "chat-mode",
        "chat-workers",
    ] {
        assert!(bare.find(key).is_none(), "{key} has no data behind it");
    }
    assert!(bare.find("chat-send").is_some());

    let mut fixed = Runtime::new(
        State::default(),
        |s, _| {
            let meta = Meta {
                harness: Some(krad_domain::AgentPreset::Codex),
                model_label: "gpt-5.2",
                ..Meta::default()
            };
            view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
        },
        (800., 600.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    fixed.frame(0.);
    assert!(fixed.find("chat-harness").is_some());
    press(&mut fixed, "chat-model");
    assert!(fixed.find("chat-model-picker").is_some());
    assert!(fixed.find("chat-model-option-0").is_none());
    assert!(fixed.find("chat-model-custom").is_some());
    assert_eq!(fixed.state.home.chat.take_action(), None);
}

fn earlier_view(m: &Model, count: usize, earlier: Earlier) -> El {
    let messages: Vec<ChatMessage> = (0..count)
        .map(|index| ChatMessage::new(Speaker::User, format!("Message {index}")))
        .collect();
    let meta = Meta {
        earlier,
        ..Meta::default()
    };
    view_with_meta(m, &messages, false, None, &[], &meta)
}

fn earlier_scene(view: fn(&State, &mut rune::Cx<State>) -> El) -> rune::Runtime<State> {
    let mut rt = rune::Runtime::new(
        State::default(),
        view,
        (700., 4000.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    rt
}

#[test]
fn show_earlier_pages_locally_before_asking_the_runtime() {
    use crate::test_support::press;
    let mut rt =
        earlier_scene(|s, _| earlier_view(&s.home.chat, PAGE_SIZE + 1, Earlier::Available));
    press(&mut rt, "chat-earlier");
    assert_eq!(rt.state.home.chat.visible, 2 * PAGE_SIZE);
    assert!(!rt.state.home.chat.take_earlier());
    assert!(rt.find("chat-earlier").is_some());
    press(&mut rt, "chat-earlier");
    assert!(rt.state.home.chat.take_earlier());
    assert!(!rt.state.home.chat.take_earlier());
}

#[test]
fn show_earlier_follows_what_the_runtime_still_holds() {
    use crate::test_support::press;
    let none = earlier_scene(|s, _| earlier_view(&s.home.chat, 2, Earlier::None));
    assert!(none.find("chat-earlier").is_none());
    let mut loading = earlier_scene(|s, _| earlier_view(&s.home.chat, 2, Earlier::Loading));
    assert!(loading.find("chat-earlier").is_some());
    press(&mut loading, "chat-earlier");
    assert!(!loading.state.home.chat.take_earlier());
    let mut available = earlier_scene(|s, _| earlier_view(&s.home.chat, 2, Earlier::Available));
    press(&mut available, "chat-earlier");
    assert!(available.state.home.chat.take_earlier());
}
