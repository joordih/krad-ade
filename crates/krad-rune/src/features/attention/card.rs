use super::{
    ago, ghost_button, submit_answer, AttentionAction, ACTION_HEIGHT, ACTION_PADDING, BLUE,
    CARD_FILL, CARD_RADIUS, FIRST, MAX_INLINE_OPTIONS,
};
use crate::{
    features::chat::Weight,
    runtime::attention_feed::format_location,
    runtime::profile::Profile,
    ui::widgets::{
        c, dot, hair, heading, label, mono, sized_button as button, strip, DARK, FAINT, GOLD,
        GREEN, MUTED, RED, SUB, WHITE,
    },
    State,
};
use krad_domain::{AcpLinkUrl, AskAnswer, AskKind, AttentionKind, PickedAnswer};
use krad_protocol::{AttentionNotice, ChatAsk, ChatCommand};
use rune::{col, row, El};
use std::time::SystemTime;

pub(super) fn front_ask<'a>(notice: &AttentionNotice, asks: &'a [ChatAsk]) -> Option<&'a ChatAsk> {
    asks.iter()
        .find(|ask| {
            ask.chat.terminal == notice.target.terminal
                && ask.chat.environment == notice.target.environment
        })
        .filter(|ask| ask.kind.attention() == notice.kind)
}

fn always_command(request: &ChatAsk) -> Option<ChatCommand> {
    let answer = match &request.kind {
        AskKind::Permission { .. } if request.can_allow_always => AskAnswer::AllowAlways,
        _ => return None,
    };
    Some(ChatCommand::AnswerAsk {
        chat: request.chat.clone(),
        ask: request.ask,
        answer,
    })
}

fn question_commands(request: &ChatAsk) -> Vec<(String, ChatCommand)> {
    let AskKind::Questions(questions) = &request.kind else {
        return Vec::new();
    };
    let [question] = questions.as_slice() else {
        return Vec::new();
    };
    if question.multi_select
        || question.text.trim().is_empty()
        || question.options.is_empty()
        || question.options.len() > MAX_INLINE_OPTIONS
    {
        return Vec::new();
    }
    question
        .options
        .iter()
        .filter(|option| !option.label.trim().is_empty())
        .map(|option| {
            (
                option.label.clone(),
                ChatCommand::AnswerAsk {
                    chat: request.chat.clone(),
                    ask: request.ask,
                    answer: AskAnswer::Answers(vec![PickedAnswer {
                        question: question.text.clone(),
                        labels: vec![option.label.clone()],
                    }]),
                },
            )
        })
        .collect()
}

fn command_box(text: &str) -> El {
    col()
        .fill(c(DARK))
        .border(1., hair())
        .radius(6.)
        .px(10.)
        .py(8.)
        .child(mono(text, 12.5, WHITE).wrap().selectable(true))
}

fn permission_detail(request: &ChatAsk) -> El {
    match &request.kind {
        AskKind::Permission {
            tool,
            summary,
            edit,
            ..
        } if edit.is_none() => {
            let body = if summary.trim().is_empty() {
                tool.as_str()
            } else {
                summary.as_str()
            };
            command_box(body)
        }
        AskKind::AcpPermission { tool, .. } if tool.edits.is_empty() => {
            let body = if tool.summary.trim().is_empty() {
                tool.name.as_str()
            } else {
                tool.summary.as_str()
            };
            command_box(body)
        }
        _ => crate::features::chat::ask_details(request).border(1., hair()),
    }
}

fn question_body(request: &ChatAsk, rest: &str) -> Option<String> {
    match &request.kind {
        AskKind::Questions(questions) => {
            if questions.len() > 1 {
                Some(format!(
                    "{} questions waiting for your answer.",
                    questions.len()
                ))
            } else if let Some(question) = questions.first() {
                let descriptions: Vec<_> = question
                    .options
                    .iter()
                    .filter_map(|option| option.description.as_deref())
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .collect();
                if !descriptions.is_empty() {
                    Some(descriptions.join(" · "))
                } else if let Some(header) = question
                    .header
                    .as_deref()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                {
                    Some(header.to_owned())
                } else {
                    (!rest.is_empty()).then(|| rest.to_owned())
                }
            } else {
                None
            }
        }
        AskKind::Plan { plan } => {
            let preview: Vec<_> = plan
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .skip(1)
                .take(2)
                .collect();
            if preview.is_empty() {
                (!rest.is_empty()).then(|| rest.to_owned())
            } else {
                Some(preview.join(" "))
            }
        }
        _ => Some(request.kind.subject()),
    }
}

fn card_title_and_detail(notice: &AttentionNotice, ask: Option<&ChatAsk>) -> (String, Option<El>) {
    let (first_line, rest_line) = notice
        .title
        .split_once('\n')
        .map_or((notice.title.trim(), ""), |(head, tail)| {
            (head.trim(), tail.trim())
        });
    let default_title = if first_line.is_empty() {
        format!("Pane {}", notice.target.terminal.as_u64())
    } else {
        first_line.to_owned()
    };
    let Some(request) = ask else {
        let detail = (!rest_line.is_empty()).then(|| label(rest_line, 13., SUB).wrap());
        return (default_title, detail);
    };
    if let AskKind::Url { agent, .. } = &request.kind {
        return (
            format!("{agent} wants to open a link"),
            Some(crate::features::chat::ask_details(request)),
        );
    }
    if notice.kind == AttentionKind::Permission {
        let title = match &request.kind {
            AskKind::Permission {
                title: Some(title), ..
            } if !title.trim().is_empty() => title.trim().to_owned(),
            _ => default_title,
        };
        return (title, Some(permission_detail(request)));
    }
    let detail = question_body(request, rest_line).map(|body| label(&body, 13., SUB).wrap());
    (default_title, detail)
}

#[derive(Clone, Copy)]
enum OpenStyle {
    Primary,
    Bordered,
    Ghost,
}

fn open_button(notice: &AttentionNotice, key: &str, style: OpenStyle) -> El {
    let selected = notice.clone();
    let button = match style {
        OpenStyle::Primary => button("Open", ACTION_HEIGHT, ACTION_PADDING, true).focusable(true),
        OpenStyle::Bordered => button("Open", ACTION_HEIGHT, ACTION_PADDING, false).focusable(true),
        OpenStyle::Ghost => ghost_button("Open"),
    };
    button
        .key(format!("open-{key}"))
        .on_press(move |s: &mut State| s.home.open_notice(&selected))
}

fn agent_actions(notice: &AttentionNotice, request: &ChatAsk, key: &str) -> El {
    let mut actions = row().w_full().gap(6.).flex_wrap();
    for (index, option) in crate::features::chat::agent_options(request)
        .into_iter()
        .enumerate()
    {
        let shown = match option.weight {
            Weight::Primary => button(&option.name, ACTION_HEIGHT, ACTION_PADDING, true),
            Weight::Bordered => button(&option.name, ACTION_HEIGHT, ACTION_PADDING, false),
            Weight::Plain => ghost_button(&option.name),
        };
        let command = option.command;
        actions = actions.child(
            shown
                .key(format!("{key}-{}-option-{index}", request.ask.0))
                .focusable(true)
                .on_press(move |s: &mut State| submit_answer(s, command.clone())),
        );
    }
    actions.child(open_button(notice, key, OpenStyle::Bordered))
}

fn permission_actions(notice: &AttentionNotice, ask: Option<&ChatAsk>, key: &str) -> El {
    if let Some(request) = ask.filter(|ask| matches!(ask.kind, AskKind::AcpPermission { .. })) {
        return agent_actions(notice, request, key);
    }
    let mut actions = row().gap(6.);
    let mut actionable = false;
    if let Some(request) = ask {
        let commands = crate::features::chat::permission_commands(request);
        if let Some((name, command)) = commands.iter().find(|(name, _)| *name == "Allow once") {
            let cmd = command.clone();
            actionable = true;
            actions = actions.child(
                button(name, ACTION_HEIGHT, ACTION_PADDING, true)
                    .key(format!("{key}-{}-{name}", request.ask.0))
                    .focusable(true)
                    .on_press(move |s: &mut State| submit_answer(s, cmd.clone())),
            );
        }
        if let Some(command) = always_command(request) {
            actionable = true;
            actions = actions.child(
                button("Always", ACTION_HEIGHT, ACTION_PADDING, false)
                    .key(format!("{key}-{}-Always", request.ask.0))
                    .focusable(true)
                    .on_press(move |s: &mut State| submit_answer(s, command.clone())),
            );
        }
        if let Some((name, command)) = commands.iter().find(|(name, _)| *name == "Deny") {
            let cmd = command.clone();
            actionable = true;
            actions = actions.child(
                ghost_button(name)
                    .key(format!("{key}-{}-{name}", request.ask.0))
                    .on_press(move |s: &mut State| submit_answer(s, cmd.clone())),
            );
        }
    }
    let style = if actionable {
        OpenStyle::Bordered
    } else {
        OpenStyle::Primary
    };
    actions.child(open_button(notice, key, style))
}

fn link_actions(request: &ChatAsk, url: &AcpLinkUrl, key: &str) -> El {
    let answer = |answer| ChatCommand::AnswerAsk {
        chat: request.chat.clone(),
        ask: request.ask,
        answer,
    };
    let open = answer(AskAnswer::Allow);
    let decline = answer(AskAnswer::Deny {
        message: "The user declined this".into(),
    });
    let target = url.clone();
    row()
        .gap(6.)
        .child(
            button("Open link", ACTION_HEIGHT, ACTION_PADDING, true)
                .key(format!("{key}-{}-Open link", request.ask.0))
                .focusable(true)
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    let open = open.clone();
                    crate::features::chat::open_link(s, target.as_str(), tx, move |s| {
                        submit_answer(s, open);
                    });
                }),
        )
        .child(
            ghost_button("Decline")
                .key(format!("{key}-{}-Decline", request.ask.0))
                .on_press(move |s: &mut State| submit_answer(s, decline.clone())),
        )
}

fn card_actions(notice: &AttentionNotice, ask: Option<&ChatAsk>, key: &str) -> El {
    match notice.kind {
        AttentionKind::Permission => permission_actions(notice, ask, key),
        AttentionKind::Ask => {
            let mut actions = row().gap(6.);
            let mut actionable = false;
            if let Some(request) = ask {
                if let AskKind::Url { url, .. } = &request.kind {
                    actionable = true;
                    actions = link_actions(request, url, key);
                } else {
                    for (index, (name, command)) in
                        question_commands(request).into_iter().enumerate()
                    {
                        actionable = true;
                        actions = actions.child(
                            button(&name, ACTION_HEIGHT, ACTION_PADDING, index == 0)
                                .key(format!("{key}-{}-option-{index}", request.ask.0))
                                .focusable(true)
                                .on_press(move |s: &mut State| submit_answer(s, command.clone())),
                        );
                    }
                }
            }
            let style = if actionable {
                OpenStyle::Bordered
            } else {
                OpenStyle::Primary
            };
            actions.child(open_button(notice, key, style))
        }
        AttentionKind::Error => {
            let retry_target = notice.clone();
            row()
                .gap(6.)
                .child(
                    button("Retry", ACTION_HEIGHT, ACTION_PADDING, true)
                        .key(format!("retry-{key}"))
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.home.inbox.pending_action =
                                Some(AttentionAction::RetryNotice(retry_target.clone()));
                        }),
                )
                .child(open_button(notice, key, OpenStyle::Bordered))
        }
        AttentionKind::Finished => {
            let seen_target = notice.clone();
            row()
                .gap(6.)
                .child(
                    button("Review", ACTION_HEIGHT, ACTION_PADDING, true)
                        .key(format!("review-{key}"))
                        .focusable(true)
                        .on_press(|s: &mut State| {
                            s.home.inbox.pending_action = Some(AttentionAction::OpenReview);
                        }),
                )
                .child(
                    button("Mark seen", ACTION_HEIGHT, ACTION_PADDING, false)
                        .key(format!("seen-{key}"))
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.home.inbox.pending_action =
                                Some(AttentionAction::MarkSeen(seen_target.clone()));
                        }),
                )
                .child(open_button(notice, key, OpenStyle::Ghost))
        }
    }
}

pub(super) fn badge(kind: AttentionKind) -> (&'static str, u32) {
    match kind {
        AttentionKind::Permission => ("Permission", GOLD),
        AttentionKind::Ask => ("Question", BLUE),
        AttentionKind::Error => ("Error", RED),
        AttentionKind::Finished => ("Finished", GREEN),
    }
}

pub(super) fn card(
    notice: &AttentionNotice,
    now: SystemTime,
    first: bool,
    ask: Option<&ChatAsk>,
    profile: Option<&Profile>,
) -> El {
    let (kind, color) = badge(notice.kind);
    let environment = notice.target.environment.as_str();
    let key = format!(
        "notice-{environment}-{}-{kind}",
        notice.target.terminal.as_u64()
    );
    let location = format_location(notice, profile);
    let meta = strip(8.)
        .child(dot(color))
        .child(label(kind, 13., SUB))
        .child(label("·", 13., FAINT))
        .child(
            label(&location, 13., MUTED)
                .grow(1.)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .child(mono(&ago(now, notice.at.into()), 12., MUTED));
    let (title, detail) = card_title_and_detail(notice, ask);
    let mut content = col()
        .key(key.clone())
        .frame_motion(crate::ui::motion::REFLOW)
        .px(12.)
        .pt(12.)
        .pb(14.)
        .mb(4.)
        .radius(CARD_RADIUS)
        .border(1., hair())
        .gap(8.)
        .fill(c(if first { FIRST } else { CARD_FILL }))
        .child(meta)
        .child(heading(&title, 14.).wrap());
    if let Some(detail) = detail {
        content = content.child(detail);
    }
    content.child(card_actions(notice, ask, &key))
}
