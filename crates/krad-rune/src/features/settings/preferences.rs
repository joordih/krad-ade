use super::{
    appearance_label, card, cycle_finished, cycle_permissions, divider, dropdown, edit_settings,
    finished_label,
    fonts::{self, Zone},
    heading_block, icons, material_label, next_appearance, next_material, next_sound,
    permissions_label, setting_row, sound_label, themes, Model, DEFAULT_CODE_FONT_SIZE, HOVER,
    INPUT_BORDER,
};
use crate::{
    ui::widgets::{c, font, label, mono, strip, WHITE},
    ui::widgets::{switch, MUTED, SUB},
    State,
};
use krad_domain::{FontSize, SidebarSurface};
use rune::{col, row, text_input, El, Family, TextEdit};

fn time_field(
    edit: &TextEdit,
    key: &'static str,
    title: &'static str,
    enabled: bool,
    accessor: fn(&mut Model) -> &mut TextEdit,
    on_change: fn(&mut Model),
) -> El {
    let style = font(13., 400.).family(Family::Mono);
    strip(0.)
        .size(60., 30.)
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .px(8.)
        .child(
            text_input(edit, style)
                .key(key)
                .label(title)
                .single_line()
                .grow(1.)
                .color(c(if enabled { WHITE } else { SUB }))
                .on_edit_opt(move |s: &mut State| s.home.settings_mut().map(accessor))
                .on_input_change(move |s: &mut State, _| edit_settings(s, on_change)),
        )
}

pub(super) fn notifications_view(m: &Model) -> El {
    let quiet_on = m.settings.attention.quiet_hours.switch.is_on();
    let quiet_control = strip(10.)
        .child(time_field(
            &m.quiet_start,
            "quiet-start",
            "Quiet hours start",
            quiet_on,
            |model| &mut model.quiet_start,
            Model::update_quiet_start,
        ))
        .child(mono("to", 13., MUTED))
        .child(time_field(
            &m.quiet_end,
            "quiet-end",
            "Quiet hours end",
            quiet_on,
            |model| &mut model.quiet_end,
            Model::update_quiet_end,
        ))
        .child(
            switch(quiet_on, false)
                .role("switch")
                .checked(quiet_on)
                .label("Quiet hours")
                .key("quiet-hours-toggle")
                .focusable(true)
                .on_press(|s: &mut State| edit_settings(s, Model::toggle_quiet_hours)),
        );
    let sound = sound_label(m.settings.attention.rules.permissions.sound);
    let list = card()
        .child(setting_row(
            "Permissions and questions",
            "Notify when Krad is in the background",
            dropdown(
                "pref-permissions",
                permissions_label(&m.settings),
                |s: &mut State| {
                    edit_settings(s, |model| model.mutate(cycle_permissions));
                },
            ),
        ))
        .child(divider())
        .child(setting_row(
            "Finished turns",
            "Only for chats you have not seen",
            dropdown(
                "pref-finished",
                finished_label(&m.settings),
                |s: &mut State| {
                    edit_settings(s, |model| model.mutate(cycle_finished));
                },
            ),
        ))
        .child(divider())
        .child(setting_row(
            "Quiet hours",
            "No notification or sound, the inbox still fills",
            quiet_control,
        ))
        .child(divider())
        .child(setting_row(
            "Attention sound",
            "For permissions and questions",
            dropdown("pref-sound", sound, |s: &mut State| {
                edit_settings(s, |model| {
                    model.mutate(|settings| {
                        let next = next_sound(settings.attention.rules.permissions.sound);
                        settings.attention.rules.permissions.sound = next;
                        settings.attention.rules.asks.sound = next;
                    });
                });
            }),
        ));
    #[cfg(target_os = "macos")]
    let list = list
        .child(divider())
        .child(dock_badge(m.settings.attention.badge.is_on()));
    col()
        .grow(1.)
        .min_w(0.)
        .child(heading_block(
            "Notifications",
            "What reaches you while Krad is in the background",
        ))
        .child(list)
}

#[cfg(target_os = "macos")]
fn dock_badge(enabled: bool) -> El {
    setting_row(
        "Dock badge",
        "Count pending alerts from unmuted sessions",
        switch(enabled, false)
            .role("switch")
            .checked(enabled)
            .label("Dock badge")
            .key("pref-dock-badge")
            .focusable(true)
            .on_press(|s: &mut State| {
                edit_settings(s, |model| {
                    model.mutate(|settings| {
                        settings.attention.badge = settings.attention.badge.toggled();
                    });
                });
            }),
    )
}

fn sidebar_island(surface: SidebarSurface) -> El {
    setting_row(
        "Sidebar island",
        "Show the sidebar as a card like the other panels",
        switch(surface.is_island(), false)
            .role("switch")
            .checked(surface.is_island())
            .label("Sidebar island")
            .key("pref-sidebar-island")
            .focusable(true)
            .press_on_return()
            .on_press(|s: &mut State| {
                edit_settings(s, |model| {
                    model.mutate(|settings| {
                        settings.sidebar.surface = settings.sidebar.surface.toggled();
                    });
                });
            }),
    )
}

fn font_stepper(size: u8, prefix: &'static str, step: fn(&mut Model, i16)) -> El {
    stepper(
        &format!("{size} pt"),
        &format!("{prefix}-font"),
        &format!("{prefix} font size"),
        step,
    )
}

fn stepper(value: &str, prefix: &str, name: &str, step: fn(&mut Model, i16)) -> El {
    let step_btn = |key: &str, glyph: &'static str, title: &str, delta: i16| {
        row()
            .size(30., 30.)
            .center()
            .radius(6.)
            .border(1., crate::ui::theme::overlay(INPUT_BORDER))
            .hover_fill(crate::ui::theme::overlay(HOVER))
            .key(format!("{prefix}-{key}"))
            .label(format!("{title} {name}"))
            .role("button")
            .focusable(true)
            .on_press(move |s: &mut State| {
                edit_settings(s, |model| step(model, delta));
            })
            .child(label(glyph, 14., WHITE))
    };
    strip(10.)
        .child(step_btn("dec", "−", "Decrease", -1))
        .child(row().min_w(48.).center().child(mono(value, 13., WHITE)))
        .child(step_btn("inc", "+", "Increase", 1))
}

pub(super) fn appearance_view(m: &Model) -> El {
    let code_size = m
        .settings
        .editor_font
        .size
        .map_or(DEFAULT_CODE_FONT_SIZE, FontSize::points);
    let list = card()
        .child(setting_row(
            "Appearance",
            "Preferred color scheme",
            dropdown(
                "pref-appearance",
                appearance_label(m.settings.appearance),
                |s: &mut State| {
                    edit_settings(s, |model| {
                        model.mutate(|settings| {
                            settings.appearance = next_appearance(settings.appearance);
                        });
                    });
                },
            ),
        ))
        .child(divider())
        .child(setting_row(
            "Window material",
            "Liquid Glass on macOS, Mica on Windows",
            dropdown(
                "pref-material",
                material_label(m.settings.window_material),
                |s: &mut State| {
                    edit_settings(s, |model| {
                        model.mutate(|settings| {
                            settings.window_material = next_material(settings.window_material);
                        });
                    });
                },
            ),
        ))
        .child(divider())
        .child(sidebar_island(m.settings.sidebar.surface))
        .child(divider())
        .child(setting_row(
            "Interface scale",
            "Size of the whole interface, also with ⌘ or Ctrl and the mouse wheel",
            stepper(
                &format!("{}%", m.settings.theme_tuning.interface_scale.percent()),
                "interface-scale",
                "interface scale",
                Model::step_interface_scale,
            ),
        ))
        .child(divider())
        .child(setting_row(
            "Icons",
            "The library the interface draws its icons from",
            icons::control(m),
        ))
        .child(divider())
        .child(setting_row(
            "UI font",
            "Used throughout the interface",
            fonts::control(m, Zone::Interface),
        ))
        .child(divider())
        .child(setting_row(
            "Code font",
            "File tabs, diffs and code blocks",
            fonts::control(m, Zone::Code),
        ))
        .child(divider())
        .child(setting_row(
            "Code font size",
            "Font size in file tabs and diffs",
            font_stepper(code_size, "code", Model::step_code_font_size),
        ));
    col()
        .grow(1.)
        .min_w(0.)
        .child(heading_block(
            "Appearance",
            "Theme, window material, icons and fonts",
        ))
        .child(themes::view(m))
        .child(list)
}

pub(super) fn terminal_view(m: &Model) -> El {
    let section = &m.sections[super::TERMINAL];
    let mut modes = strip(2.).role("radiogroup").label("Copy mode");
    for mode in krad_domain::CopyMode::all() {
        let active = mode == m.settings.copy_mode;
        let mut option = row()
            .h(30.)
            .px(10.)
            .center()
            .radius(5.)
            .key(format!("copy-mode-{mode:?}"))
            .label(mode.display_name())
            .role("radio")
            .checked(active)
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut State| {
                edit_settings(s, |model| {
                    model.mutate(|settings| settings.copy_mode = mode);
                });
            })
            .child(label(
                mode.display_name(),
                13.,
                if active { WHITE } else { SUB },
            ));
        if active {
            option = option.fill(c(crate::ui::widgets::SELECTED));
        } else {
            option = option.hover_fill(crate::ui::theme::overlay(HOVER));
        }
        modes = modes.child(option);
    }
    let size = m
        .settings
        .terminal_font
        .size
        .map_or(DEFAULT_CODE_FONT_SIZE, FontSize::points);
    let list = card()
        .child(setting_row(
            "Copy mode",
            if cfg!(target_os = "macos") {
                "Use ⌘C, copy when selecting text, or both"
            } else {
                "Use Ctrl+Shift+C, copy when selecting text, or both"
            },
            modes,
        ))
        .child(divider())
        .child(setting_row(
            "Terminal font",
            "Choose an installed monospace family",
            fonts::control(m, Zone::Terminal),
        ))
        .child(divider())
        .child(setting_row(
            "Terminal font size",
            "Base size before tab zoom",
            font_stepper(size, "terminal", Model::step_terminal_font_size),
        ));
    col()
        .grow(1.)
        .min_w(0.)
        .child(heading_block(section.name, section.subtitle))
        .child(list)
}
