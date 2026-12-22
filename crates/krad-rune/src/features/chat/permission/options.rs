use super::{
    ask_details, col, ink, label, row, AcpPermissionKind, AskAnswer, AskKind, ChatAsk, ChatCommand,
    El, State, TextStyle, DARK, DECLINED_MESSAGE, FG, LIGHT, SOFT,
};

const CANCEL: &str = "Cancel";
const TEXT_SIZE: f32 = 14.;
const TEXT_LINE: f32 = 20.;
const PRIMARY_WEIGHT: f32 = 500.;
const BUTTON_HEIGHT: f32 = 32.;
const BUTTON_PAD_X: f32 = 12.;
const BUTTON_PAD_Y: f32 = 6.;
const BUTTON_RADIUS: f32 = 6.;
const BUTTON_GAP: f32 = 6.;
const ACTIONS_TOP: f32 = 2.;
const CARD_GAP: f32 = 10.;
const HOVER_ALPHA: f32 = 0.06;
const BORDER_WIDTH: f32 = 1.;
const BORDER_ALPHA: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weight {
    Primary,
    Bordered,
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AgentOption {
    pub(crate) name: String,
    pub(crate) command: ChatCommand,
    pub(crate) weight: Weight,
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

pub(crate) fn agent_options(request: &ChatAsk) -> Vec<AgentOption> {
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
    let mut actions = row().w_full().gap(BUTTON_GAP).mt(ACTIONS_TOP).flex_wrap();
    for (index, option) in agent_options(request).into_iter().enumerate() {
        let AgentOption {
            name,
            command,
            weight,
        } = option;
        let caption = match weight {
            Weight::Primary => label(&name, TEXT_SIZE, DARK)
                .font(TextStyle::new(TEXT_SIZE, PRIMARY_WEIGHT).lh(TEXT_LINE)),
            Weight::Bordered => label(&name, TEXT_SIZE, FG),
            Weight::Plain => label(&name, TEXT_SIZE, SOFT),
        };
        let button = row()
            .key(format!("chat-ask-{}-option-{index}", request.ask.0))
            .focusable(true)
            .label(name)
            .role("button")
            .px(BUTTON_PAD_X)
            .min_h(BUTTON_HEIGHT)
            .py(BUTTON_PAD_Y)
            .max_w_full()
            .radius(BUTTON_RADIUS)
            .center()
            .hover_fill(crate::ui::theme::wash().alpha(HOVER_ALPHA))
            .on_press(move |s: &mut State| {
                s.home.answer(command.clone());
            });
        let button = match weight {
            Weight::Primary => button.fill(ink(LIGHT)).hover_fill(ink(FG)),
            Weight::Bordered => {
                button.border(BORDER_WIDTH, crate::ui::theme::wash().alpha(BORDER_ALPHA))
            }
            Weight::Plain => button,
        };
        actions = actions.child(button.child(caption.wrap()));
    }
    col()
        .gap(CARD_GAP)
        .child(ask_details(request))
        .child(actions)
}
