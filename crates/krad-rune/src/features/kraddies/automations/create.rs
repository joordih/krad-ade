use super::{
    super::{
        caption, scroll, KraddieRecord, NewAutomationForm, TriggerPreset, NEW_AUTOMATION_STARTS_OFF,
    },
    close, close_button, sheet_frame,
};
use crate::{
    ui::widgets::{
        button, c, font, medium, small, space, BAD, BODY, FG, INSET, MUTED, SELECTED, SUB,
    },
    State,
};
use krad_domain::{AutomationId, KraddieId};
use rune::{col, row, text_input, El};

fn form_chip(title: impl Into<String>, active: bool) -> El {
    let title = title.into();
    row()
        .h(28.)
        .px(10.)
        .center()
        .radius(6.)
        .fill(c(if active { SELECTED } else { INSET }))
        .border(
            1.,
            crate::ui::theme::wash().alpha(if active { 0.16 } else { 0.08 }),
        )
        .focusable(true)
        .role("button")
        .label(title.clone())
        .child(caption(title, 12., if active { FG } else { SUB }))
}

fn new_automation_owners(records: &[KraddieRecord], selected_owner: &KraddieId) -> El {
    let mut owners = row().gap(6.).w_full().scroll_x();
    for (i, record) in records.iter().enumerate() {
        let id = record.person.id();
        owners = owners.child(
            form_chip(record.person.name.as_str(), &id == selected_owner)
                .key(format!("auto-owner-{i}"))
                .on_press(move |s: &mut State| {
                    if let Some(current) = &mut s.home.kraddies.creating_automation {
                        current.owner = id.clone();
                        current.error = None;
                    }
                }),
        );
    }
    owners
}

fn new_automation_triggers(selected: TriggerPreset) -> El {
    let mut triggers = row().gap(6.);
    for preset in TriggerPreset::ALL {
        triggers = triggers.child(
            form_chip(preset.label(), selected == preset)
                .key(format!("auto-trigger-{}", preset.label()))
                .on_press(move |s: &mut State| {
                    if let Some(current) = &mut s.home.kraddies.creating_automation {
                        current.trigger = preset;
                    }
                }),
        );
    }
    triggers
}

pub(in crate::features::kraddies) fn new_automation_sheet(
    form: &NewAutomationForm,
    records: &[KraddieRecord],
    width: f32,
) -> El {
    let header = row()
        .h(56.)
        .pl(20.)
        .pr(12.)
        .gap(10.)
        .center_y()
        .child(medium("New automation"))
        .child(space())
        .child(close_button());
    let mut body = scroll()
        .padding(20.)
        .gap(16.)
        .child(
            col()
                .gap(6.)
                .child(small("Kraddie"))
                .child(new_automation_owners(records, &form.owner)),
        )
        .child(
            col().gap(6.).child(small("Name")).child(
                text_input(&form.name, font(14., 400.))
                    .key("new-automation-name")
                    .label("Automation name")
                    .single_line()
                    .h(36.)
                    .px(12.)
                    .radius(6.)
                    .fill(c(INSET))
                    .border(1., crate::ui::theme::wash().alpha(0.1))
                    .color(c(FG))
                    .placeholder("e.g. Nightly deps audit", c(MUTED))
                    .on_edit_opt(|s: &mut State| {
                        s.home
                            .kraddies
                            .creating_automation
                            .as_mut()
                            .map(|f| &mut f.name)
                    }),
            ),
        )
        .child(
            col()
                .gap(6.)
                .child(small("Saved trigger"))
                .child(new_automation_triggers(form.trigger))
                .child(
                    caption(NEW_AUTOMATION_STARTS_OFF, 13., MUTED).key("new-automation-starts-off"),
                ),
        )
        .child(
            col().gap(6.).child(small("Instructions")).child(
                text_input(&form.instructions, font(14., 400.).lh(20.))
                    .key("new-automation-instructions")
                    .label("Automation instructions")
                    .return_inserts_newline(true)
                    .min_h(100.)
                    .padding(12.)
                    .radius(6.)
                    .fill(c(INSET))
                    .border(1., crate::ui::theme::wash().alpha(0.08))
                    .color(c(BODY))
                    .placeholder("What should this routine do?", c(MUTED))
                    .on_edit_opt(|s: &mut State| {
                        s.home
                            .kraddies
                            .creating_automation
                            .as_mut()
                            .map(|f| &mut f.instructions)
                    }),
            ),
        );
    if let Some(error) = &form.error {
        body = body.child(caption(error, 13., BAD).wrap().w_full());
    }
    body = body.child(new_automation_actions(records, &form.owner));
    sheet_frame("new-automation-sheet", width, header, body)
}

fn new_automation_actions(records: &[KraddieRecord], selected: &KraddieId) -> El {
    let mut actions = row().gap(8.).center_y();
    if let Some(owner) = records.iter().find(|r| &r.person.id() == selected) {
        let kraddie_id = owner.person.id();
        let next_id = AutomationId::after(owner.routines.iter().map(|r| &r.automation.id));
        actions = actions.child(
            button("Create automation", true)
                .key("create-automation-submit")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home
                        .kraddies
                        .submit_new_automation(kraddie_id.clone(), next_id);
                }),
        );
    } else {
        actions = actions.child(
            caption(
                "This Kraddie is no longer available. Choose another Kraddie.",
                13.,
                BAD,
            )
            .key("auto-owner-missing")
            .role("alert")
            .wrap()
            .min_w(0.)
            .grow(1.),
        );
    }
    actions.child(
        button("Cancel", false)
            .key("create-automation-cancel")
            .focusable(true)
            .on_press(close),
    )
}
