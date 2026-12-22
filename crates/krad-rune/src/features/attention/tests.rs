use super::*;
use crate::test_support::press;
use krad_domain::{
    AttentionTarget, EnvironmentName, Question, QuestionOption, TerminalId, Timestamp, ToolKind,
};
use krad_protocol::{AgentRef, ChatAskId};
use rune::{Env, Runtime};
use std::time::{Duration, UNIX_EPOCH};

fn test_env() -> Env {
    Env {
        system_dark: true,
        scale: 1.,
    }
}

#[test]
fn permission_only_matches_the_front_request_in_the_correct_chat() {
    let environment = EnvironmentName::new("local".into());
    let target = AttentionTarget::new(environment.clone(), TerminalId(7));
    let notice = AttentionNotice {
        target,
        kind: AttentionKind::Permission,
        title: "Read".into(),
        at: Timestamp::from(UNIX_EPOCH),
    };
    let mut ask = ChatAsk {
        chat: AgentRef {
            environment,
            terminal: TerminalId(8),
        },
        ask: ChatAskId(10),
        kind: AskKind::Permission {
            tool: "Read".into(),
            kind: ToolKind::Read,
            summary: "Cargo.toml".into(),
            title: None,
            edit: None,
        },
        can_allow_always: true,
    };
    assert!(front_ask(&notice, std::slice::from_ref(&ask)).is_none());
    ask.chat.terminal = TerminalId(7);
    let mut other = ask.clone();
    other.kind = AskKind::Questions(Vec::new());
    assert!(front_ask(&notice, &[other, ask.clone()]).is_none());
    assert_eq!(front_ask(&notice, std::slice::from_ref(&ask)), Some(&ask));
}

#[test]
fn notice_age_uses_the_runtime_timestamp() {
    for (elapsed, expected) in [
        (0, "now"),
        (40, "40s"),
        (120, "2m"),
        (7200, "2h"),
        (86400, "1d"),
    ] {
        assert_eq!(
            ago(UNIX_EPOCH + Duration::from_secs(elapsed), UNIX_EPOCH),
            expected
        );
    }
}

#[test]
fn filters_keep_real_targets_and_reset_without_dismissing() {
    let mut rt = Runtime::new(
        State::default(),
        |s, cx| {
            let (width, height) = cx.window_size();
            let notices =
                [AttentionKind::Permission, AttentionKind::Ask].map(|kind| AttentionNotice {
                    target: AttentionTarget::new(
                        EnvironmentName::new("local".into()),
                        TerminalId(7),
                    ),
                    title: kind.display_name().into(),
                    kind,
                    at: Timestamp::from(UNIX_EPOCH),
                });
            col()
                .w_full()
                .h_full()
                .child(view(&s.home.inbox, &notices, width, height, &[]))
        },
        (420., 560.),
        test_env(),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("open-notice-local-7-Permission").is_some());
    press(&mut rt, "inbox-Asks");
    assert!(rt.find("open-notice-local-7-Permission").is_none());
    assert!(rt.find("open-notice-local-7-Question").is_some());
    press(&mut rt, "inbox-Errors");
    assert!(rt.find("empty-inbox").is_none());
    assert!(rt.find("inbox-no-matches").is_some());
    press(&mut rt, "inbox-clear-filter");
    assert_eq!(
        crate::test_support::focused(&rt).as_deref(),
        Some("inbox-All")
    );
    assert!(rt.find("inbox-clear-filter").is_none());
    assert!(rt.find("open-notice-local-7-Permission").is_some());
}

fn sample_dock_data() -> (Vec<AttentionNotice>, Vec<AttentionNotice>, Vec<ChatAsk>) {
    let env_name = EnvironmentName::new("local".into());
    let notices = vec![
        AttentionNotice {
            target: AttentionTarget::new(env_name.clone(), TerminalId(1)),
            kind: AttentionKind::Permission,
            title: "bus worker wants to run a command".into(),
            at: Timestamp::from(UNIX_EPOCH),
        },
        AttentionNotice {
            target: AttentionTarget::new(env_name.clone(), TerminalId(2)),
            kind: AttentionKind::Ask,
            title: "Keep the v1 framing as a fallback?".into(),
            at: Timestamp::from(UNIX_EPOCH),
        },
        AttentionNotice {
            target: AttentionTarget::new(env_name.clone(), TerminalId(3)),
            kind: AttentionKind::Error,
            title: "Fix SSH reconnect stopped".into(),
            at: Timestamp::from(UNIX_EPOCH),
        },
        AttentionNotice {
            target: AttentionTarget::new(env_name.clone(), TerminalId(4)),
            kind: AttentionKind::Finished,
            title: "Model picker redesign finished".into(),
            at: Timestamp::from(UNIX_EPOCH),
        },
    ];
    let history = vec![AttentionNotice {
        target: AttentionTarget::new(env_name.clone(), TerminalId(9)),
        kind: AttentionKind::Finished,
        title: "Pipeline passed on !412".into(),
        at: Timestamp::from(UNIX_EPOCH),
    }];
    let asks = vec![
        ChatAsk {
            chat: AgentRef {
                environment: env_name.clone(),
                terminal: TerminalId(1),
            },
            ask: ChatAskId(11),
            kind: AskKind::Permission {
                tool: "Bash".into(),
                kind: ToolKind::Shell,
                summary: "cargo test -p krad-runtime".into(),
                title: None,
                edit: None,
            },
            can_allow_always: true,
        },
        ChatAsk {
            chat: AgentRef {
                environment: env_name,
                terminal: TerminalId(2),
            },
            ask: ChatAskId(12),
            kind: AskKind::Questions(vec![Question {
                text: "Keep the v1 framing as a fallback?".into(),
                header: Some("Transport".into()),
                options: vec![
                    QuestionOption {
                        label: "Keep fallback".into(),
                        description: Some("Keep both paths".into()),
                    },
                    QuestionOption {
                        label: "Drop v1".into(),
                        description: None,
                    },
                ],
                multi_select: false,
            }]),
            can_allow_always: false,
        },
    ];
    (notices, history, asks)
}

#[test]
fn docked_panel_wires_rich_actions_quiet_hours_and_earlier_today() {
    let (notices, _, asks) = sample_dock_data();
    let err_notice = notices[2].clone();
    let done_notice = notices[3].clone();
    let perm_ask = asks[0].clone();
    let question_ask = asks[1].clone();
    let mut rt = Runtime::new(
        State::default(),
        |s, cx| {
            let (width, _) = cx.window_size();
            let (notices, history, asks) = sample_dock_data();
            row().w_full().h_full().child(docked_view(
                &s.home.inbox,
                &notices,
                &history,
                &asks,
                None,
                QuietHours {
                    enabled: true,
                    blocked: None,
                },
                width,
            ))
        },
        (440., 900.),
        test_env(),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);

    assert!(rt.find("earlier-today").is_some());
    assert!(rt.find("history-0").is_some());

    press(&mut rt, "Quiet hours");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::ToggleQuietHours)
    );
    assert_eq!(rt.state.home.inbox.take_action(), None);

    press(&mut rt, "notice-local-1-Permission-11-Always");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::Answer(ChatCommand::AnswerAsk {
            chat: perm_ask.chat,
            ask: perm_ask.ask,
            answer: AskAnswer::AllowAlways,
        }))
    );

    press(&mut rt, "notice-local-2-Question-12-option-0");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::Answer(ChatCommand::AnswerAsk {
            chat: question_ask.chat,
            ask: question_ask.ask,
            answer: AskAnswer::Answers(vec![PickedAnswer {
                question: "Keep the v1 framing as a fallback?".into(),
                labels: vec!["Keep fallback".into()],
            }]),
        }))
    );

    press(&mut rt, "retry-notice-local-3-Error");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::RetryNotice(err_notice))
    );

    press(&mut rt, "review-notice-local-4-Finished");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::OpenReview)
    );

    press(&mut rt, "seen-notice-local-4-Finished");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::MarkSeen(done_notice))
    );

    press(&mut rt, "Close inbox");
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::Close)
    );
}

fn acp_dock_data() -> (Vec<AttentionNotice>, Vec<ChatAsk>) {
    let (mut notices, _, mut asks) = sample_dock_data();
    notices.truncate(1);
    asks.truncate(1);
    let option = |id: &str, name: &str, kind| krad_domain::AcpPermissionOption {
        id: krad_domain::AcpPermissionOptionId(id.into()),
        name: name.into(),
        kind,
    };
    asks[0].kind = AskKind::AcpPermission {
        tool: krad_domain::ToolCall {
            id: None,
            name: "Shell".into(),
            kind: ToolKind::Shell,
            summary: "cargo test".into(),
            edits: Vec::new(),
        },
        options: vec![
            option(
                "never",
                "Always reject",
                krad_domain::AcpPermissionKind::RejectAlways,
            ),
            option(
                "once",
                "Allow once",
                krad_domain::AcpPermissionKind::AllowOnce,
            ),
        ],
    };
    (notices, asks)
}

#[test]
fn the_card_of_an_acp_permission_offers_the_options_of_its_agent() {
    let mut rt = Runtime::new(
        State::default(),
        |s, cx| {
            let (width, _) = cx.window_size();
            let (notices, asks) = acp_dock_data();
            row().w_full().h_full().child(docked_view(
                &s.home.inbox,
                &notices,
                &[],
                &asks,
                None,
                QuietHours {
                    enabled: true,
                    blocked: None,
                },
                width,
            ))
        },
        (440., 900.),
        test_env(),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("notice-local-1-Permission-11-option-2").is_none());
    press(&mut rt, "notice-local-1-Permission-11-option-1");
    let (_, asks) = acp_dock_data();
    assert_eq!(
        rt.state.home.inbox.take_action(),
        Some(AttentionAction::Answer(ChatCommand::AnswerAsk {
            chat: asks[0].chat.clone(),
            ask: asks[0].ask,
            answer: AskAnswer::Chosen(krad_domain::AcpPermissionOptionId("never".into())),
        }))
    );
}
