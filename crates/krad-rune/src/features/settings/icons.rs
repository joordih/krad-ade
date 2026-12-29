use super::{
    edit_settings,
    fonts::{picker_button, picker_option, popover},
    Model,
};
use crate::{
    ui::{
        glyphs::{Glyph, Mark},
        tokens::{label, FG, SEARCH, SOFT},
    },
    State,
};
use krad_domain::IconSet;
use rune::{col, row, El, Tx};

const KEY: &str = "pref-icon-set";
const TITLE: &str = "Icons";
const SAMPLE_SIZE: f32 = 16.;
const SAMPLE_GAP: f32 = 10.;
const SAMPLES: [Mark; 5] = [
    SEARCH,
    Mark::new(Glyph::Folder, "M2 4h4l2 2h6v7H2z"),
    Mark::new(Glyph::Chat, "M2 2h12v9H7l-4 3v-3H2zM5 5h6M5 8h4"),
    Mark::new(Glyph::Command, "M2 3h12v10H2zM5 6l2 2-2 2M8.5 10H11"),
    Mark::new(Glyph::Edit, "M10.5 3 13 5.5 5.5 13H3v-2.5ZM9 4.5 11.5 7"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Picker {
    #[default]
    Closed,
    Open,
}

impl Model {
    fn choose_icons(&mut self, set: IconSet) {
        self.icons = Picker::Closed;
        self.mutate(|settings| settings.icon_set = set);
    }
}

pub(super) fn control(m: &Model) -> El {
    let shown = m.settings.icon_set.label();
    let is_open = m.icons == Picker::Open;
    let trigger = picker_button(m, KEY, TITLE, shown, label(shown, 13., FG), is_open);
    if !m.editable() {
        return trigger;
    }
    let trigger = trigger.on_press(|s: &mut State| {
        edit_settings(s, |model| model.icons = Picker::Open);
    });
    if !is_open {
        return trigger;
    }
    row()
        .child(trigger)
        .child(
            menu(m.settings.icon_set).modal_tx(true, |s: &mut State, tx: &mut Tx| {
                edit_settings(s, |model| model.icons = Picker::Closed);
                tx.focus(KEY, false);
            }),
        )
}

fn samples(set: IconSet, color: u32) -> El {
    SAMPLES
        .iter()
        .fold(row().gap(SAMPLE_GAP).center_y(), |samples, mark| {
            samples.child(mark.view_from(set, SAMPLE_SIZE, color))
        })
}

fn option(set: IconSet, is_selected: bool) -> El {
    let color = if is_selected { FG } else { SOFT };
    let value = row()
        .center_y()
        .child(label(set.label(), 13., color).grow(1.).min_w(0.))
        .child(samples(set, color));
    picker_option(
        format!("icon-set-{}", set.label()),
        set.label(),
        is_selected,
        value,
    )
    .on_press(move |s: &mut State, tx: &mut Tx| {
        edit_settings(s, |model| model.choose_icons(set));
        tx.focus(KEY, false);
    })
}

fn menu(current: IconSet) -> El {
    let list = IconSet::ALL.into_iter().fold(
        col().role("listbox").label(TITLE).focus_group(),
        |list, set| list.child(option(set, set == current)),
    );
    popover("icon-set-picker", KEY).child(list)
}
