use super::{
    ask_details, col, ink, label, row, AcpPermissionKind, AskAnswer, AskKind, ChatAsk, ChatCommand,
    El, State, TextStyle, DARK, DECLINED_MESSAGE, FG, LIGHT, SOFT,
};

const CANCEL: &str = "Cancel";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Weight {
    Primary,
    Bordered,
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct AgentOption {
    pub(super) name: String,
    pub(super) command: ChatCommand,
    weight: Weight,
}

const fn order(kind: AcpPermissionKind) -> usize {
    match kind {
        AcpPermissionKind::AllowOnce => 0,
        AcpPermissionKind::AllowAlways => 1,
        AcpPermissionKind::RejectOnce => 2,
        AcpPermissionKind::RejectAlways => 3,
    }
}

const fn rejects(kind: AcpPermissionKind) -> bool {
    matches!(
        kind,
        AcpPermissionKind::RejectOnce | AcpPermissionKind::RejectAlways
    )
}

pub(super) fn agent_options(request: &ChatAsk) -> Vec<AgentOption> {
    let AskKind::AcpPermission { options, .. } = &request.kind else {
        return Vec::new();
    };
    let command = |answer| ChatCommand::AnswerAsk {
        chat: request.chat.clone(),
        ask: request.ask,
        answer,
    };
    let mut offered: Vec<_> = options
        .iter()
        .filter(|option| options.iter().filter(|other| other.id == option.id).count() == 1)
        .filter(|option| option.kind != AcpPermissionKind::AllowAlways || request.can_allow_always)
        .collect();
    offered.sort_by_key(|option| order(option.kind));
    let can_reject = offered.iter().any(|option| rejects(option.kind));
    let mut shown: Vec<AgentOption> = offered
        .into_iter()
        .enumerate()
        .map(|(index, option)| AgentOption {
            name: if option.name.trim().is_empty() {
                option.id.0.clone()
            } else {
                option.name.clone()
            },
            command: command(AskAnswer::Chosen(option.id.clone())),
            weight: match option.kind {
                AcpPermissionKind::AllowOnce if index == 0 => Weight::Primary,
                AcpPermissionKind::AllowOnce | AcpPermissionKind::AllowAlways => Weight::Bordered,
                AcpPermissionKind::RejectOnce | AcpPermissionKind::RejectAlways => Weight::Plain,
            },
        })
        .collect();
    if !can_reject {
        shown.push(AgentOption {
            name: CANCEL.to_owned(),
            command: command(AskAnswer::Deny {
                message: DECLINED_MESSAGE.to_owned(),
            }),
            weight: Weight::Plain,
        });
    }
    shown
}

pub(super) fn agent_card(request: &ChatAsk) -> El {
    let mut actions = row().w_full().gap(6.).mt(2.).flex_wrap();
    for (index, option) in agent_options(request).into_iter().enumerate() {
        let AgentOption {
            name,
            command,
            weight,
        } = option;
        let caption = match weight {
            Weight::Primary => label(&name, 14., DARK).font(TextStyle::new(14., 500.).lh(20.)),
            Weight::Bordered => label(&name, 14., FG),
            Weight::Plain => label(&name, 14., SOFT),
        };
        let button = row()
            .key(format!("chat-ask-{}-option-{index}", request.ask.0))
            .focusable(true)
            .label(name)
            .role("button")
            .px(12.)
            .min_h(32.)
            .py(6.)
            .max_w_full()
            .radius(6.)
            .center()
            .hover_fill(crate::ui::theme::wash().alpha(0.06))
            .on_press(move |s: &mut State| {
                s.home.answer(command.clone());
            });
        let button = match weight {
            Weight::Primary => button.fill(ink(LIGHT)).hover_fill(ink(FG)),
            Weight::Bordered => button.border(1., crate::ui::theme::wash().alpha(0.1)),
            Weight::Plain => button,
        };
        actions = actions.child(button.child(caption.wrap()));
    }
    col().gap(10.).child(ask_details(request)).child(actions)
}
