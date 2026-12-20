use gpui_kit::{
    div, AnyElement, ClickEvent, Context, ElementId, FontWeight, IntoElement, ParentElement,
    StatefulInteractiveElement as _, Styled as _,
};
use krad_domain::{Effort, TerminalId};
use krad_protocol::ChatCommand;
use std::rc::Rc;

use super::super::super::context_menu::{MenuAction, MenuEntry};
use super::super::super::EnvironmentShell;
use super::super::composer::control_pill;
use super::super::ChatView;
use super::{AcpChoice, AcpOffers};
use crate::components::{icon, tooltip_view, IconName};
use crate::theme::{palette, ICON_XS};

const MODE_PREFIX: &str = "acp-mode";
const OPTION_PREFIX: &str = "acp-option";
const MODE_HEADER: &str = "Mode";
const TOOLTIP_MODE: &str = "The agent's mode";
const TOOLTIP_OPTION: &str = "The agent's setting";

pub(super) struct Picker {
    id: ElementId,
    glyph: Option<IconName>,
    pub(super) label: String,
    tooltip: &'static str,
    entries: Vec<MenuEntry>,
}

fn element_id(prefix: &str, id: TerminalId, index: usize) -> ElementId {
    ElementId::Name(format!("{prefix}-{}-{index}", id.as_u64()).into())
}

fn header(text: &str, entries: impl Iterator<Item = MenuEntry>) -> Vec<MenuEntry> {
    std::iter::once(MenuEntry::Header(text.to_owned()))
        .chain(entries)
        .collect()
}

impl AcpOffers {
    pub(super) fn mode_picker(&self, id: TerminalId) -> Option<Picker> {
        let modes = self.modes()?;
        let label = modes
            .current_mode()
            .map_or_else(|| modes.current.0.clone(), |mode| mode.name.clone());
        let entries = modes.available.iter().map(|mode| {
            MenuEntry::checked(
                mode.name.clone(),
                mode.id == modes.current,
                MenuAction::ChooseAcp(id, AcpChoice::Mode(mode.id.clone())),
            )
        });
        Some(Picker {
            id: element_id(MODE_PREFIX, id, 0),
            glyph: Some(IconName::Lock),
            label,
            tooltip: TOOLTIP_MODE,
            entries: header(MODE_HEADER, entries),
        })
    }

    pub(super) fn option_pickers(&self, id: TerminalId) -> impl Iterator<Item = Picker> + '_ {
        self.options().enumerate().map(move |(index, option)| {
            let label = option
                .current_choice()
                .map_or_else(|| option.current.0.clone(), |choice| choice.name.clone());
            let entries = option.choices.iter().map(|choice| {
                MenuEntry::checked(
                    choice.name.clone(),
                    choice.value == option.current,
                    MenuAction::ChooseAcp(
                        id,
                        AcpChoice::Option(option.id.clone(), choice.value.clone()),
                    ),
                )
            });
            Picker {
                id: element_id(OPTION_PREFIX, id, index),
                glyph: Some(IconName::Flash),
                label,
                tooltip: TOOLTIP_OPTION,
                entries: header(&option.name, entries),
            }
        })
    }
}

impl EnvironmentShell {
    fn picker_pill(picker: Picker, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let Picker {
            id,
            glyph,
            label,
            tooltip,
            entries,
        } = picker;
        let entries = Rc::new(entries);
        control_pill(id, pal)
            .tooltip(move |_, cx| tooltip_view(tooltip.into(), cx))
            .on_click(
                cx.listener(move |this: &mut Self, event: &ClickEvent, _, cx| {
                    this.open_menu_above(event, entries.to_vec(), cx);
                }),
            )
            .children(glyph.map(|glyph| icon(glyph, ICON_XS, pal.text_muted)))
            .child(div().font_weight(FontWeight::MEDIUM).child(label))
            .child(icon(IconName::ChevronDown, ICON_XS, pal.text_subtle))
            .into_any_element()
    }

    pub(in crate::environment_shell) fn acp_mode_control(
        id: TerminalId,
        chat: &ChatView,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picker = chat.chat.structured()?.acp.mode_picker(id)?;
        Some(Self::picker_pill(picker, cx))
    }

    pub(in crate::environment_shell) fn acp_option_controls(
        id: TerminalId,
        chat: &ChatView,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(structured) = chat.chat.structured() else {
            return Vec::new();
        };
        let pickers: Vec<Picker> = structured.acp.option_pickers(id).collect();
        pickers
            .into_iter()
            .map(|picker| Self::picker_pill(picker, cx))
            .collect()
    }

    fn acp_offers_of(&self, id: TerminalId) -> Option<&AcpOffers> {
        self.live(&self.chat_place())?
            .chats
            .get(&id)?
            .chat
            .structured()
            .map(|structured| &structured.acp)
    }

    pub(in crate::environment_shell) fn choose_acp_effort(
        &mut self,
        id: TerminalId,
        effort: Effort,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(choices) = self
            .acp_offers_of(id)
            .filter(|offers| offers.effort().is_some())
            .map(|offers| offers.effort_choices(effort))
        else {
            return false;
        };
        for choice in choices {
            self.choose_acp(id, choice, cx);
        }
        if let Some(structured) = self
            .envs
            .get_mut(&self.active)
            .and_then(|live| live.chats.get_mut(&id))
            .and_then(|view| view.chat.structured_mut())
        {
            structured.effort_was = structured.effort;
            structured.effort = Some(effort);
        }
        true
    }

    pub(in crate::environment_shell) fn switch_acp_fast(
        &mut self,
        id: TerminalId,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        let choice = self
            .acp_offers_of(id)
            .and_then(|offers| offers.fast_choice(on));
        if let Some(choice) = choice {
            self.choose_acp(id, choice, cx);
        }
    }

    pub(in crate::environment_shell) fn choose_acp(
        &mut self,
        id: TerminalId,
        choice: AcpChoice,
        cx: &mut Context<Self>,
    ) {
        let place = self.chat_place();
        let Some(structured) = self
            .live_mut(&place)
            .and_then(|live| live.chats.get_mut(&id))
            .and_then(|view| view.chat.structured_mut())
        else {
            return;
        };
        if !structured.acp.chose(&choice) {
            return;
        }
        let chosen_mode = match &choice {
            AcpChoice::Mode(mode) => Some(mode.clone()),
            AcpChoice::Option(..) => None,
        };
        self.post_runtime_chat(&place, id, |chat| match choice {
            AcpChoice::Mode(mode) => ChatCommand::SetAcpMode { chat, mode },
            AcpChoice::Option(option, value) => ChatCommand::SetAcpOption {
                chat,
                option,
                value,
            },
        });
        if let (Some(local), Some(mode)) = (place.local().cloned(), chosen_mode) {
            self.remember_agent_mode(&local, id, &mode, cx);
        }
        cx.notify();
    }
}
