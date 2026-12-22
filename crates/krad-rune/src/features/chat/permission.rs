use super::{
    col, ink, label, mono, row, spacer, AcpPermissionKind, AskAnswer, AskKind, ChatAsk,
    ChatCommand, El, LineChange, ScrollSpec, State, TextStyle, COMPOSER_WIDTH, DARK, DIM, ERROR,
    FG, LIGHT, RAISED, SOFT,
};
use krad_domain::ToolKind;

mod response;
pub(crate) use response::{valid_answer, Response};

const ALLOW_ONCE: &str = "Allow once";
const ALWAYS: &str = "Always";
const DENY: &str = "Deny";
const DECLINED_MESSAGE: &str = "The user declined this";
const DETAILS_MAX_HEIGHT: f32 = 160.;

fn acp_option(
    options: &[krad_domain::AcpPermissionOption],
    kind: AcpPermissionKind,
) -> Option<AskAnswer> {
    let mut matches = options.iter().filter(|option| option.kind == kind);
    let option = matches.next()?;
    if matches.next().is_some() || options.iter().filter(|other| other.id == option.id).count() != 1
    {
        return None;
    }
    Some(AskAnswer::Chosen(option.id.clone()))
}

pub(crate) fn permission_commands(request: &ChatAsk) -> Vec<(&'static str, ChatCommand)> {
    let choices = [
        (ALLOW_ONCE, AcpPermissionKind::AllowOnce, true),
        (
            ALWAYS,
            AcpPermissionKind::AllowAlways,
            request.can_allow_always,
        ),
        (DENY, AcpPermissionKind::RejectOnce, true),
    ];
    choices
        .into_iter()
        .filter(|(_, _, enabled)| *enabled)
        .filter_map(|(name, kind, _)| {
            let answer = match (&request.kind, kind) {
                (AskKind::Permission { .. }, AcpPermissionKind::AllowOnce) => AskAnswer::Allow,
                (AskKind::Permission { .. }, AcpPermissionKind::AllowAlways) => {
                    AskAnswer::AllowAlways
                }
                (AskKind::Permission { .. }, _) => AskAnswer::Deny {
                    message: DECLINED_MESSAGE.into(),
                },
                (AskKind::AcpPermission { options, .. }, _) => acp_option(options, kind)?,
                (AskKind::Questions(_) | AskKind::Plan { .. }, _) => return None,
            };
            Some((
                name,
                ChatCommand::AnswerAsk {
                    chat: request.chat.clone(),
                    ask: request.ask,
                    answer,
                },
            ))
        })
        .collect()
}

fn tool_title(tool: &str, kind: ToolKind, summary: &str, edit_path: Option<&str>) -> String {
    let target = edit_path
        .filter(|path| !path.is_empty())
        .or_else(|| (!summary.is_empty()).then_some(summary));
    match kind {
        ToolKind::Shell => format!("{tool} wants to run a command"),
        ToolKind::Edit => target.map_or_else(
            || format!("{tool} wants to edit a file"),
            |path| format!("{tool} wants to edit {path}"),
        ),
        ToolKind::Read => target.map_or_else(
            || format!("{tool} wants to read a file"),
            |path| format!("{tool} wants to read {path}"),
        ),
        ToolKind::Search => format!("{tool} wants to search"),
        ToolKind::Fetch => format!("{tool} wants to fetch a URL"),
        ToolKind::Subagent => format!("{tool} wants to launch a subagent"),
        _ => format!("{tool} wants permission"),
    }
}

pub(super) fn request_title(request: &ChatAsk) -> String {
    match &request.kind {
        AskKind::Permission {
            tool,
            kind,
            summary,
            edit,
            ..
        } => tool_title(tool, *kind, summary, edit.as_ref().map(|e| e.path.as_str())),
        AskKind::AcpPermission { tool, .. } => tool_title(
            &tool.name,
            tool.kind,
            &tool.summary,
            tool.edits.first().map(|e| e.path.as_str()),
        ),
        AskKind::Questions(_) => "Needs your input".to_owned(),
        AskKind::Plan { .. } => "Ready to review the plan".to_owned(),
    }
}

pub(crate) fn ask_details(request: &ChatAsk) -> El {
    let (title, summary, edits) = match &request.kind {
        AskKind::Permission {
            title,
            summary,
            edit,
            ..
        } => (title.as_deref(), summary.as_str(), edit.as_slice()),
        AskKind::AcpPermission { tool, .. } => (None, tool.summary.as_str(), tool.edits.as_slice()),
        AskKind::Questions(_) | AskKind::Plan { .. } => (None, "", &[][..]),
    };
    let command_text = if summary.trim().is_empty() {
        request.kind.subject()
    } else {
        summary.to_owned()
    };
    let mut details = col()
        .gap(4.)
        .px(12.)
        .py(9.)
        .fill(ink(DARK))
        .border(1., crate::ui::theme::wash().alpha(0.08))
        .radius(6.)
        .max_h(DETAILS_MAX_HEIGHT)
        .scroll(ScrollSpec::default());
    if let Some(title) = title {
        details = details.child(label(title, 13., SOFT).wrap());
    }
    details = details.child(mono(command_text, 13., FG).wrap_anywhere().selectable(true));
    for edit in edits {
        details = details.child(mono(&edit.path, 13., SOFT).wrap().selectable(true));
        for line in &edit.lines {
            let (prefix, color) = match line.change {
                LineChange::Kept => (" ", SOFT),
                LineChange::Gap => ("…", DIM),
                LineChange::Removed => ("−", ERROR),
                LineChange::Added => ("+", crate::ui::ONLINE),
            };
            details = details.child(
                mono(format!("{prefix}{}", line.text), 12., color)
                    .wrap()
                    .selectable(true),
            );
        }
    }
    details
}

fn ordinary(request: &ChatAsk) -> El {
    let commands = permission_commands(request);
    let mut actions = row().gap(6.).mt(2.);
    if commands.is_empty() {
        actions = actions.child(
            label(
                "This request needs a response in the full client.",
                13.,
                SOFT,
            )
            .wrap(),
        );
    }
    for (name, command) in commands {
        let primary = name == ALLOW_ONCE;
        let bordered = name == ALWAYS;
        let mut button = row()
            .key(format!("chat-ask-{}-{name}", request.ask.0))
            .focusable(true)
            .label(name)
            .role("button")
            .px(if bordered { 13. } else { 12. })
            .h(32.)
            .radius(6.)
            .center()
            .hover_fill(crate::ui::theme::wash().alpha(0.06))
            .on_press(move |s: &mut State| {
                s.home.answer(command.clone());
            });
        if primary {
            button = button.fill(ink(LIGHT)).hover_fill(ink(FG));
        } else if bordered {
            button = button.border(1., crate::ui::theme::wash().alpha(0.1));
        }
        let caption = if primary {
            label(name, 14., DARK).font(TextStyle::new(14., 500.).lh(20.))
        } else if bordered {
            label(name, 14., FG)
        } else {
            label(name, 14., SOFT)
        };
        actions = actions.child(button.child(caption));
    }
    col().gap(10.).child(ask_details(request)).child(actions)
}

pub(super) fn permission(
    request: &ChatAsk,
    count: usize,
    response: &Response,
    height: Option<f32>,
) -> El {
    let content = match &request.kind {
        AskKind::Questions(questions) => response.questions(request, questions),
        AskKind::Plan { plan } => response.plan(request, plan),
        _ => ordinary(request),
    };
    let mut title = row()
        .center_y()
        .gap(8.)
        .child(crate::ui::dot(crate::ui::WAITING))
        .child(
            label(request_title(request), 14., SOFT)
                .shrink()
                .min_w(0.)
                .truncate_fade(),
        );
    if count > 1 {
        title = title
            .child(spacer())
            .child(label(format!("{count} pending"), 13., DIM));
    }
    let mut card = col()
        .key(format!("chat-ask-{}", request.ask.0))
        .w_full()
        .max_w(COMPOSER_WIDTH);
    if let Some(height) = height {
        card = card.h(height);
    }
    card.py(15.)
        .px(17.)
        .gap(10.)
        .radius(10.)
        .fill(ink(RAISED))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .child(title)
        .child(content)
}
