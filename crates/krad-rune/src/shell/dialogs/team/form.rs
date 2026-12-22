mod role;
use super::{Form, Load, Menu, Model, AGENTS, LEADER_CHANGED};
use crate::{
    shell::{
        content::{caption, item, menu_surface},
        workspace::action,
    },
    ui::{INK, MUTED, SELECTED},
    State,
};
use rune::{col, row, spacer, text_input, El, ScrollSpec, TextEdit, TextStyle};
const DESCRIPTION: &str = "Four agents share your project and receive your message. Text only.";
const FLOW: &str = "Leader + Planner   →   Coder   →   Reviewer   →   Leader summary";
const WIDTH: f32 = 760.;
const MARGIN: f32 = 16.;

fn input(edit: &TextEdit) -> El {
    text_input(edit, TextStyle::new(13., 400.).lh(18.))
        .single_line()
        .h(32.)
        .px(8.)
        .py(7.)
        .radius(6.)
        .color(crate::ui::theme::color(INK))
        .fill(crate::ui::theme::color(SELECTED))
        .grow(1.)
        .min_w(0.)
}

fn profiles(m: &Model) -> El {
    let mut list = row().w_full().gap(4.).scroll_x();
    if let Load::Ready(teams) = &m.teams.profiles {
        for (i, team) in teams.iter().enumerate() {
            list = list.child(
                item(false)
                    .key(format!("team-profile-{i}"))
                    .role("button")
                    .label(team.name.clone())
                    .press_on_return()
                    .child(caption(&team.name, INK))
                    .on_press(move |s: &mut State| {
                        if let Load::Ready(profiles) = &s.home.teams.profiles {
                            s.home.teams.form = profiles.get(i).map(Form::from);
                        }
                    }),
            );
        }
    }
    list
}

fn actions(m: &Model, form: &Form) -> El {
    let mut buttons = row().w_full().items_center().gap(6.).flex_wrap();
    if m.teams
        .owner
        .as_ref()
        .is_some_and(|id| m.teams.runs.contains_key(id))
    {
        return buttons.child(action("Stop team").on_press(|s: &mut State| {
            s.home.cancel_team();
            s.home.menu = Menu::Closed;
        }));
    }
    buttons = buttons
        .child(action("Use solo").on_press(|s: &mut State| {
            s.home.chat.team = None;
            s.home.chat.team_status = None;
            s.home.menu = Menu::Closed;
        }))
        .child(spacer());
    if let Some(role) = role::incompatible(m, form) {
        return buttons.child(
            caption(
                &format!("Choose an available effort for the {role} model."),
                MUTED,
            )
            .wrap(),
        );
    }
    let profile = match form.profile() {
        Ok(profile) => profile,
        Err(reason) => return buttons.child(caption(reason, MUTED).wrap()),
    };
    if matches!(m.teams.profiles, Load::Ready(_)) && !matches!(m.teams.save, Load::Pending(_)) {
        let saved = profile.clone();
        if matches!(&m.teams.save, Load::Ready(teams) if teams.contains(&profile)) {
            buttons = buttons.child(caption("Profile saved", MUTED).key("team-saved"));
        }
        let replace = matches!(&m.teams.profiles,Load::Ready(teams) if teams.iter().any(|t|t.name==profile.name));
        buttons = buttons.child(
            action(if replace {
                "Update profile"
            } else {
                "Save profile"
            })
            .on_press(move |s: &mut State| s.home.save_team(saved.clone())),
        );
    }
    if m.leader().as_ref() != Some(&profile.roles[0]) {
        return col()
            .gap(6.)
            .child(caption(LEADER_CHANGED, MUTED).wrap())
            .child(
                buttons.child(action("Use current leader").on_press(|s: &mut State| {
                    if let Some((agent, id)) = s.home.leader() {
                        if let Some(form) = &mut s.home.teams.form {
                            form.efforts[0] = None;
                            form.roles[0] = (
                                agent,
                                TextEdit::new(id.as_ref().map_or("", krad_domain::ModelId::as_str)),
                            );
                        }
                    }
                })),
            );
    }
    buttons.child(
        action("Use in this chat")
            .fill(crate::ui::theme::color(SELECTED))
            .on_press(move |s: &mut State| {
                if s.home.leader().as_ref() == Some(&profile.roles[0]) {
                    if let Some(key) = s.home.chat_key() {
                        s.home.teams.results.remove(&key);
                    }
                    s.home.chat.team = Some(profile.clone());
                    s.home.chat.team_status = None;
                    s.home.menu = Menu::Closed;
                }
            }),
    )
}

pub(in crate::shell) fn view(m: &Model, width: f32, height: f32) -> El {
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let mut panel = menu_surface()
        .key("team-dialog")
        .label("Orchestrator")
        .role("dialog")
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h((height - 2. * MARGIN).max(0.))
        .scroll(ScrollSpec::default())
        .padding(MARGIN)
        .gap(10.)
        .child(
            row()
                .items_center()
                .child(caption("Orchestrator", INK))
                .child(spacer())
                .child(action("Close").on_press(|s: &mut State| s.home.menu = Menu::Closed)),
        );
    if !m.can_create() || m.bridge.read_only() {
        return panel.child(caption("Requires a writable local project.", MUTED));
    }
    let Some(form) = &m.teams.form else {
        return panel;
    };
    panel = panel
        .child(
            col()
                .w((w - 2. * MARGIN).max(0.))
                .child(caption(DESCRIPTION, MUTED).wrap())
                .child(caption(FLOW, MUTED).wrap()),
        )
        .child(profiles(m))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.)
                .h(32.)
                .child(caption("Profile name", MUTED))
                .child(
                    input(&form.name)
                        .key("team-name")
                        .label("Profile name")
                        .on_edit_opt(|s: &mut State| Some(&mut s.home.teams.form.as_mut()?.name)),
                ),
        );
    let content_width = w - 2. * MARGIN;
    panel = panel.children(role::headings(content_width));
    for i in 0..form.roles.len() {
        panel = panel.child(role::view(m, form, i, content_width));
    }
    for load in [&m.teams.profiles, &m.teams.save] {
        if let Load::Failed(reason) = load {
            panel = panel.child(caption(reason, MUTED).wrap());
        }
    }

    panel.child(actions(m, form))
}
