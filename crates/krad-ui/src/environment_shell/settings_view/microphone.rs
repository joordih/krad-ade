use gpui_kit::{
    div, px, rgb, AnyElement, AppContext as _, ClickEvent, Context, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, StatefulInteractiveElement, Styled,
};
use krad_domain::MicrophoneName;
use krad_voice::microphones;

use super::super::context_menu::{MenuAction, MenuEntry, MenuPlacement};
use super::{form_row, EnvironmentShell};
use crate::components::{icon, IconName};
use crate::theme::{palette, ICON_SM, LINE_SM, RADIUS_SM, SPACE_2, TEXT_SM};

const MICROPHONE_LABEL: &str = "Microphone";
const MICROPHONE_HINT: &str = "The input dictation records from. If the chosen microphone is unplugged, the system default is used.";
const SYSTEM_DEFAULT_LABEL: &str = "System default";
const PICKER_ID: &str = "voice-microphone";
const PICKER_W: f32 = 220.0;
const PICKER_H: f32 = 28.0;

fn microphone_entries(
    current: Option<&MicrophoneName>,
    available: Vec<MicrophoneName>,
) -> Vec<MenuEntry> {
    let missing = current
        .filter(|chosen| !available.contains(chosen))
        .cloned();
    std::iter::once(MenuEntry::checked(
        SYSTEM_DEFAULT_LABEL,
        current.is_none(),
        MenuAction::SetMicrophone(None),
    ))
    .chain(available.into_iter().chain(missing).map(|name| {
        MenuEntry::checked(
            name.to_string(),
            current == Some(&name),
            MenuAction::SetMicrophone(Some(name)),
        )
    }))
    .collect()
}

impl EnvironmentShell {
    pub(super) fn microphone_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let shown = self
            .runtime
            .settings
            .voice
            .microphone
            .as_ref()
            .map_or_else(|| SYSTEM_DEFAULT_LABEL.to_owned(), ToString::to_string);
        let picker = div()
            .id(PICKER_ID)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SPACE_2))
            .w(px(PICKER_W))
            .h(px(PICKER_H))
            .px(px(SPACE_2))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(pal.border)
            .bg(pal.bg_hover)
            .cursor_pointer()
            .text_size(px(TEXT_SM))
            .line_height(px(LINE_SM))
            .on_click(cx.listener(|_: &mut Self, event: &ClickEvent, _, cx| {
                let Point { x, y }: Point<Pixels> = event.position();
                Self::open_microphone_menu((x.as_f32(), y.as_f32()), cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(pal.text_strong))
                    .child(shown),
            )
            .child(icon(IconName::ChevronDown, ICON_SM, pal.text_muted))
            .into_any_element();
        form_row(MICROPHONE_LABEL, Some(MICROPHONE_HINT), picker, pal)
    }

    fn open_microphone_menu(origin: (f32, f32), cx: &mut Context<Self>) {
        let listing = cx.background_spawn(async move { microphones() });
        cx.spawn(async move |this, cx| {
            let available = listing.await;
            this.update(cx, |shell, cx| {
                let entries =
                    microphone_entries(shell.runtime.settings.voice.microphone.as_ref(), available);
                shell.open_menu(origin, MenuPlacement::Below, entries, cx);
            })
            .unwrap_or_default();
        })
        .detach();
    }

    pub(in crate::environment_shell) fn set_microphone(
        &mut self,
        microphone: Option<MicrophoneName>,
        cx: &mut Context<Self>,
    ) {
        if self.runtime.settings.voice.microphone == microphone {
            return;
        }
        self.edit_settings(cx, |settings| settings.voice.microphone = microphone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(entries: &[MenuEntry]) -> Vec<(String, bool)> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item { label, checked, .. } => Some((label.clone(), *checked)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_system_default_comes_first_and_is_ticked_without_a_choice() {
        let available = vec![MicrophoneName::new("USB Headset")];
        assert_eq!(
            labels(&microphone_entries(None, available)),
            [
                (SYSTEM_DEFAULT_LABEL.to_owned(), true),
                ("USB Headset".to_owned(), false),
            ]
        );
    }

    #[test]
    fn a_chosen_microphone_that_is_unplugged_stays_listed_and_ticked() {
        let chosen = MicrophoneName::new("Webcam");
        let available = vec![MicrophoneName::new("USB Headset")];
        assert_eq!(
            labels(&microphone_entries(Some(&chosen), available)),
            [
                (SYSTEM_DEFAULT_LABEL.to_owned(), false),
                ("USB Headset".to_owned(), false),
                ("Webcam".to_owned(), true),
            ]
        );
    }
}
