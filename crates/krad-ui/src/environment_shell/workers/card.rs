use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};
use krad_domain::{AgentState, EnvironmentName, TerminalId, ToolKind};
use krad_protocol::ChatLaunch;
use std::collections::HashMap;

use super::super::ask::WorkerAsk;
use super::super::chat::{AnswerPart, ChatMessage};
use super::super::spending::spend_caption;
use super::super::EnvironmentShell;
use crate::components::{agent_status, icon, IconName, StatusKind};
use crate::theme::{
    level_fill, palette, Palette, SurfaceLevel, ICON_SM, LINE_SM, LINE_XS, RADIUS_MD, SPACE_1_5,
    SPACE_2, SPACE_3, TEXT_SM, TEXT_XS,
};

const CARD_PREFIX: &str = "surface-worker";
const WORKER_LABEL: &str = "Worker";
const STARTING_LABEL: &str = "Starting…";
const CLOSED_LABEL: &str = "Finished · open to read or continue it";
pub(in crate::environment_shell) const NEEDS_YOU_LABEL: &str = "needs you";
const SPAWN_VERB: &str = " spawn ";
const ESCAPE: char = '\\';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::environment_shell) struct WorkerCard {
    pub(in crate::environment_shell) terminal: TerminalId,
    pub(in crate::environment_shell) task: String,
    pub(in crate::environment_shell) state: Option<AgentState>,
    pub(in crate::environment_shell) activity: Option<String>,
    pub(in crate::environment_shell) ask: Option<WorkerAsk>,
    pub(in crate::environment_shell) spent: Option<String>,
}

fn spawned_worker<'a>(command: &str, cards: &'a [WorkerCard]) -> Option<&'a WorkerCard> {
    if cards.is_empty() || !command.contains(krad_extensions::host::HOST_CLI_PROGRAM) {
        return None;
    }
    if !command.contains(SPAWN_VERB) {
        return None;
    }
    let command = unescaped(command);
    cards.iter().find(|card| {
        let task = unescaped(card.task.trim());
        !task.is_empty() && command.contains(task.as_str())
    })
}

pub(in crate::environment_shell) fn worker_card_spots<'a>(
    message: &ChatMessage,
    cards: &'a [WorkerCard],
) -> HashMap<usize, &'a WorkerCard> {
    if cards.is_empty() {
        return HashMap::new();
    }
    let mut latest: HashMap<TerminalId, (usize, &WorkerCard)> = HashMap::new();
    for (at, part) in message.parts.iter().enumerate() {
        let AnswerPart::Tool(call) = part else {
            continue;
        };
        if call.kind != ToolKind::Shell {
            continue;
        }
        let failed = call
            .id
            .as_ref()
            .and_then(|tool| message.tool_outputs.get(tool))
            .is_some_and(|output| output.failure.is_some());
        if failed {
            continue;
        }
        if let Some(card) = spawned_worker(&call.summary, cards) {
            latest.insert(card.terminal, (at, card));
        }
    }
    latest.into_values().collect()
}

fn unescaped(text: &str) -> String {
    text.chars().filter(|char| *char != ESCAPE).collect()
}

fn latest_activity(messages: &[ChatMessage]) -> Option<String> {
    messages
        .iter()
        .rev()
        .flat_map(|message| message.parts.iter().rev())
        .find_map(|part| match part {
            AnswerPart::Tool(call) => Some(format!("{} {}", call.name, call.summary)),
            AnswerPart::Text(text) => text
                .lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_owned),
            AnswerPart::Thinking(_) | AnswerPart::Ask(_) => None,
        })
}

fn shown_activity(launch: ChatLaunch, messages: &[ChatMessage]) -> Option<String> {
    if launch == ChatLaunch::Starting {
        return Some(STARTING_LABEL.to_owned());
    }
    latest_activity(messages)
}

fn shown_state(card: &WorkerCard) -> Option<AgentState> {
    if card.ask.is_some() {
        return Some(AgentState::WaitingForInput);
    }
    card.state
}

fn status_mark(state: Option<AgentState>, pal: &Palette) -> AnyElement {
    match state {
        Some(state) => agent_status(StatusKind::Agent(state), ICON_SM, pal).into_any_element(),
        None => icon(IconName::Tick, ICON_SM, pal.text_muted).into_any_element(),
    }
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn worker_cards(
        &self,
        lead_chat: TerminalId,
    ) -> Vec<WorkerCard> {
        let env = &self.active;
        let Some(live) = self.envs.get(env) else {
            return Vec::new();
        };
        let Some(lead) = live
            .data
            .session_led_by(lead_chat)
            .and_then(|session| live.data.lead(session))
        else {
            return Vec::new();
        };
        lead.workers
            .iter()
            .map(|worker| {
                let open = worker.session.is_some();
                let state = open
                    .then(|| {
                        live.data
                            .nodes
                            .iter()
                            .find(|node| node.id == worker.terminal)
                    })
                    .flatten()
                    .map(|node| node.state);
                WorkerCard {
                    terminal: worker.terminal,
                    task: worker.task.clone(),
                    state,
                    activity: self.worker_activity(env, worker.terminal, open),
                    ask: open.then(|| self.worker_ask(worker.terminal)).flatten(),
                    spent: spend_caption(&live.data.worker_spend(worker)),
                }
            })
            .collect()
    }

    fn worker_activity(
        &self,
        env: &EnvironmentName,
        terminal: TerminalId,
        open: bool,
    ) -> Option<String> {
        if !open {
            return Some(CLOSED_LABEL.to_owned());
        }
        let chat = &self.envs.get(env)?.chats.get(&terminal)?.chat;
        let launch = chat
            .structured()
            .map_or(ChatLaunch::Answered, |structured| structured.launch);
        shown_activity(launch, &chat.messages)
    }

    pub(in crate::environment_shell) fn worker_card(
        owner: TerminalId,
        card: &WorkerCard,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        let terminal = card.terminal;
        div()
            .id(ElementId::Name(SharedString::from(format!(
                "{CARD_PREFIX}-{}-{}",
                owner.as_u64(),
                terminal.as_u64()
            ))))
            .flex()
            .flex_col()
            .gap(px(SPACE_1_5))
            .px(px(SPACE_3))
            .py(px(SPACE_2))
            .rounded(px(RADIUS_MD))
            .bg(level_fill(SurfaceLevel::Pane, pal.bg_panel, cx))
            .cursor_pointer()
            .hover(|style| style.bg(pal.bg_hover))
            .text_size(px(TEXT_SM))
            .line_height(px(LINE_SM))
            .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                this.go_to_worker(terminal, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(SPACE_1_5))
                    .child(icon(IconName::Workflow, ICON_SM, pal.text_muted))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(pal.text_strong))
                            .child(WORKER_LABEL),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(pal.text_muted))
                            .child(card.task.clone()),
                    )
                    .when(card.ask.is_some(), |header| {
                        header.child(
                            div()
                                .flex_none()
                                .text_size(px(TEXT_XS))
                                .line_height(px(LINE_XS))
                                .text_color(rgb(pal.attention_text))
                                .child(NEEDS_YOU_LABEL),
                        )
                    })
                    .children(card.spent.as_ref().map(|spent| {
                        div()
                            .flex_none()
                            .text_size(px(TEXT_XS))
                            .line_height(px(LINE_XS))
                            .text_color(rgb(pal.text_muted))
                            .child(spent.clone())
                    }))
                    .child(status_mark(shown_state(card), pal))
                    .child(icon(IconName::ChevronRight, ICON_SM, pal.text_muted)),
            )
            .children(card.ask.as_ref().map(|ask| Self::worker_ask_row(ask, cx)))
            .children(
                card.activity
                    .as_ref()
                    .filter(|_| card.ask.is_none())
                    .map(|activity| {
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(TEXT_XS))
                            .line_height(px(LINE_XS))
                            .text_color(rgb(pal.text_muted))
                            .child(activity.clone())
                    }),
            )
            .into_any_element()
    }

    pub(in crate::environment_shell) fn go_to_worker(
        &mut self,
        terminal: TerminalId,
        cx: &mut Context<Self>,
    ) {
        let env = self.active.clone();
        if !self.reopen_worker(&env, terminal, cx) {
            return;
        }
        self.focus_terminal(terminal, cx);
        cx.notify();
        self.save_view();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::Speaker;

    fn card(terminal: u64, task: &str) -> WorkerCard {
        WorkerCard {
            terminal: TerminalId(terminal),
            task: task.to_owned(),
            state: None,
            activity: None,
            ask: None,
            spent: None,
        }
    }

    #[test]
    fn a_spawn_command_finds_the_worker_it_started_by_its_task() {
        let cards = [
            card(3, "Fix the login form"),
            card(4, "Write the \"retry\" tests"),
        ];
        let command = r#"krad-ade-agents spawn --agent claude "Write the \"retry\" tests""#;
        assert_eq!(spawned_worker(command, &cards), Some(&cards[1]));
        let listing = "krad-ade-agents list";
        assert_eq!(spawned_worker(listing, &cards), None);
        let other = "cargo spawn Fix the login form";
        assert_eq!(spawned_worker(other, &cards), None);
    }

    #[test]
    fn a_starting_worker_reads_starting_until_the_runtime_says_it_answered() {
        let brief = [ChatMessage::new(
            Speaker::User,
            "Fix the login form".to_owned(),
        )];
        assert_eq!(
            shown_activity(ChatLaunch::Starting, &brief).as_deref(),
            Some(STARTING_LABEL)
        );
        assert_eq!(
            shown_activity(ChatLaunch::Answered, &brief),
            latest_activity(&brief)
        );
    }

    #[test]
    fn a_worker_shows_one_card_at_the_last_spawn_that_did_not_fail() {
        use super::super::super::chat::fold_entry;
        use krad_domain::{AgentPreset, ChatEntry, ChatEvent, ToolCall, ToolOutput, ToolUseId};

        let spawn = r#"krad-ade-agents spawn --agent claude "Fix the login form""#;
        let call = |step: &str| ToolCall {
            id: Some(ToolUseId::from(step)),
            name: "run_command".to_owned(),
            kind: ToolKind::Shell,
            summary: spawn.to_owned(),
            edits: Vec::new(),
        };
        let output = |step: &str, exit_code| ChatEvent::ToolOutput {
            tool: ToolUseId::from(step),
            output: ToolOutput {
                text: "agent bus I/O failure".to_owned(),
                truncated: false,
                exit_code: Some(exit_code),
                signal: None,
            },
        };
        let mut messages = Vec::new();
        fold_entry(
            &mut messages,
            &ChatEntry::User {
                text: "start a worker".to_owned(),
                preset: AgentPreset::Antigravity,
                model: None,
                images: Vec::new(),
            },
        );
        for event in [
            ChatEvent::Tool(call("sandboxed")),
            output("sandboxed", 1),
            ChatEvent::Tool(call("denied")),
            ChatEvent::Tool(call("ran")),
            output("ran", 0),
        ] {
            fold_entry(&mut messages, &ChatEntry::Event(event));
        }
        let cards = [card(3, "Fix the login form")];
        let Some(message) = messages.last() else {
            unreachable!("the tools fold into one answer");
        };
        let spots = worker_card_spots(message, &cards);
        assert_eq!(spots.len(), 1);
        assert_eq!(spots.get(&2), Some(&&cards[0]));
    }
}
