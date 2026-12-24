use super::{super::INPUT_BORDER, reveal, set_all, Model, Plugin};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::settings::{card, divider, edit_settings, heading_block, HOVER},
    ui::{
        provider,
        tokens::icon as glyph,
        widgets::{c, font, label, strip, switch, BAD, MUTED, SELECTED, SUB, WHITE},
        SEARCH,
    },
    State,
};
use krad_domain::{enabled_count, LibrarySkill, SkillHarness, SkillKind};
use rune::{col, el, icon, row, text_input, El, ScrollSpec};

const ROW: f32 = 60.;
const MAX_HEIGHT: f32 = ROW * 9.;
const MARK: f32 = 16.;
const SEGMENT_HEIGHT: f32 = 26.;
const QUERY: &str = "Search skills, agents and commands";
const TITLE: &str = "Skills & plugins";
const SUBTITLE: &str =
    "Turned off ones stay on disk but are not offered from the composer or given to Gateway chats";
const LOADING: &str = "Looking for skills…";
const EMPTY: &str = "No skills, agents or commands found.";
const UNMATCHED: &str = "Nothing matches these filters.";
const NO_PLACE: &str = "Open a workspace to read its library.";
const CLASH: &str = "Same name, other content";
const REVEAL: &str = "Reveal the file";
const FOLDER: Mark = Mark::new(Glyph::Folder, "M2 4h4l2 2h6v7H2z");
const PLUGIN: Mark = Mark::new(Glyph::Plug, "M6 2v3M10 2v3M4 5h8v3a4 4 0 0 1-8 0zM8 12v2.5");
const SHARED: Mark = Mark::new(Glyph::Layers, "M2 5.5 8 3l6 2.5L8 8zM2 9.5 8 12l6-2.5");

pub(super) const fn mark(kind: SkillKind) -> Mark {
    match kind {
        SkillKind::Skill => Mark::new(
            Glyph::Sparkle,
            "M8 2l1.5 4.5L14 8l-4.5 1.5L8 14l-1.5-4.5L2 8l4.5-1.5z",
        ),
        SkillKind::Agent => Mark::new(
            Glyph::Agent,
            "M8 8a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5M3 13.5a5 5 0 0 1 10 0",
        ),
        SkillKind::Command => Mark::new(Glyph::Command, "M2 3h12v10H2zM5 6l2 2-2 2M8.5 10H11"),
    }
}

fn harness_mark(harness: SkillHarness) -> El {
    match harness {
        SkillHarness::Shared => el()
            .size(MARK, MARK)
            .child(glyph(SHARED, MARK, MUTED))
            .help(harness.label()),
        _ => provider::mark(harness.label()),
    }
}

fn segment(
    key: String,
    name: &'static str,
    selected: bool,
    choose: impl Fn(&mut Model) + 'static,
) -> El {
    let item = strip(0.)
        .key(key)
        .label(name)
        .role("radio")
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .h(SEGMENT_HEIGHT)
        .px(9.)
        .radius(5.)
        .on_press(move |s: &mut State| edit_settings(s, &choose))
        .child(label(name, 12.5, if selected { WHITE } else { SUB }));
    if selected {
        item.fill(c(SELECTED))
    } else {
        item.hover_fill(crate::ui::theme::overlay(HOVER))
    }
}

fn track(title: &'static str) -> El {
    row()
        .label(title)
        .role("radiogroup")
        .focus_group()
        .padding(2.)
        .gap(2.)
        .radius(7.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
}

fn filters(m: &Model) -> El {
    let filter = &m.library.filter;
    let mut kinds = track("Kind").child(segment(
        "skills-kind-all".into(),
        "All",
        filter.kind.is_none(),
        |m| m.filter_kind(None),
    ));
    for kind in SkillKind::ALL {
        kinds = kinds.child(segment(
            format!("skills-kind-{}", kind.label()),
            match kind {
                SkillKind::Skill => "Skills",
                SkillKind::Agent => "Agents",
                SkillKind::Command => "Commands",
            },
            filter.kind == Some(kind),
            move |m| m.filter_kind(Some(kind)),
        ));
    }
    let mut harnesses = track("Harness").child(segment(
        "skills-harness-all".into(),
        "Any harness",
        filter.harness.is_none(),
        |m| m.filter_harness(None),
    ));
    for harness in SkillHarness::ALL {
        harnesses = harnesses.child(segment(
            format!("skills-harness-{}", harness.label()),
            harness.label(),
            filter.harness == Some(harness),
            move |m| m.filter_harness(Some(harness)),
        ));
    }
    col()
        .gap(8.)
        .child(row().child(kinds))
        .child(row().child(harnesses))
}

fn search(m: &Model) -> El {
    strip(8.)
        .h(36.)
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .px(10.)
        .child(icon(crate::ui::glyphs::Glyph::Search.or(&SEARCH), 14.).color(c(MUTED)))
        .child(
            text_input(&m.library.query, font(14., 400.))
                .key("skills-search")
                .label(QUERY)
                .single_line()
                .grow(1.)
                .color(c(WHITE))
                .placeholder(QUERY, c(MUTED))
                .on_edit_opt(|s: &mut State| s.home.settings_mut().map(|m| &mut m.library.query))
                .on_input_change(|s: &mut State, _| edit_settings(s, |m| m.library.refilter())),
        )
}

fn toggle(m: &Model, key: String, name: &str, on: bool, set: impl Fn(&mut State) + 'static) -> El {
    let control = switch(on, true)
        .key(key)
        .role("switch")
        .checked(on)
        .label(name.to_owned());
    if m.editable() {
        control.focusable(true).press_on_return().on_press(set)
    } else {
        control.aria_disabled(true)
    }
}

fn plugin_row(m: &Model, index: usize, plugin: &Plugin) -> El {
    let on = plugin.is_enabled(&m.settings);
    let keys = plugin.keys.clone();
    strip(12.)
        .key(format!("plugin-{index}"))
        .h(ROW)
        .child(glyph(PLUGIN, MARK, if on { SUB } else { MUTED }))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(&plugin.name, 14., if on { WHITE } else { MUTED }).truncate())
                .child(label(&plugin.contents(), 13., SUB).truncate()),
        )
        .child(provider::mark(SkillHarness::ClaudeCode.label()))
        .child(toggle(
            m,
            format!("plugin-switch-{index}"),
            &plugin.name,
            on,
            move |s| {
                edit_settings(s, |m| m.mutate(|settings| set_all(settings, &keys, !on)));
            },
        ))
}

fn scopes(skill: &LibrarySkill) -> String {
    skill
        .scopes()
        .iter()
        .map(|scope| scope.label())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn places(skill: &LibrarySkill) -> String {
    skill
        .places
        .iter()
        .map(|place| {
            let plugin = place
                .plugin
                .as_ref()
                .map_or_else(String::new, |plugin| format!(" (plugin {plugin})"));
            format!(
                "{}{plugin}: {}",
                place.harness.label(),
                place.file.display()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn skill_row(s: &State, row: usize) -> El {
    let Some((m, index, skill)) = s.home.settings_ref().and_then(|m| {
        let index = *m.library.shown.get(row)?;
        Some((m, index, m.library.skills.get(index)?))
    }) else {
        return el();
    };
    let on = m.settings.skills.is_enabled(&skill.key);
    let key = skill.key.clone();
    let mut line = strip(12.)
        .h(ROW)
        .px(8.)
        .radius(6.)
        .hover_fill(crate::ui::theme::overlay(HOVER))
        .child(glyph(
            mark(skill.key.kind),
            MARK,
            if on { SUB } else { MUTED },
        ))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(&skill.key.name, 14., if on { WHITE } else { MUTED }).truncate())
                .children(
                    (!skill.description.is_empty())
                        .then(|| label(&skill.description, 13., SUB).truncate()),
                ),
        );
    if skill.clash {
        line = line.child(
            label(CLASH, 12., SUB)
                .px(7.)
                .py(2.)
                .radius(5.)
                .border(1., crate::ui::theme::overlay(INPUT_BORDER)),
        );
    }
    line.child(label(&scopes(skill), 12., MUTED))
        .child(
            strip(4.).children(
                skill
                    .harnesses()
                    .into_iter()
                    .map(|harness| harness_mark(harness).help(places(skill))),
            ),
        )
        .child(
            el().key(format!("skill-reveal-{index}"))
                .role("button")
                .label(REVEAL)
                .help(REVEAL)
                .focusable(true)
                .press_on_return()
                .size(24., 24.)
                .center()
                .radius(5.)
                .hover_fill(crate::ui::theme::overlay(HOVER))
                .child(glyph(FOLDER, 14., MUTED))
                .on_press(move |s: &mut State| reveal(s, index)),
        )
        .child(toggle(
            m,
            format!("skill-switch-{index}"),
            &skill.key.name,
            on,
            move |s| {
                edit_settings(s, |m| {
                    m.mutate(|settings| settings.skills.set_enabled(key.clone(), !on));
                });
            },
        ))
}

fn message(m: &Model) -> Option<(&str, u32)> {
    let library = &m.library;
    if let Some(problem) = library.problem() {
        return Some((problem, BAD));
    }
    if library.is_loading() {
        return Some((LOADING, SUB));
    }
    if library.place.is_none() {
        return Some((NO_PLACE, SUB));
    }
    match (library.skills.is_empty(), library.shown.is_empty()) {
        (true, _) => Some((EMPTY, SUB)),
        (false, true) => Some((UNMATCHED, SUB)),
        _ => None,
    }
}

pub(in crate::features::settings) fn view(m: &Model) -> El {
    let library = &m.library;
    let mut page = col()
        .gap(16.)
        .min_w(0.)
        .child(heading_block(TITLE, SUBTITLE));
    if !library.plugins.is_empty() {
        let mut list = card();
        for (index, plugin) in library.plugins.iter().enumerate() {
            if index > 0 {
                list = list.child(divider());
            }
            list = list.child(plugin_row(m, index, plugin));
        }
        page = page
            .child(label("Plugins", 15., WHITE))
            .child(list.key("plugins"));
    }
    let count = format!(
        "{} of {} on",
        enabled_count(&library.skills, &m.settings.skills),
        library.skills.len()
    );
    page = page
        .child(
            strip(8.)
                .child(label("Library", 15., WHITE).grow(1.))
                .child(label(&count, 13., MUTED)),
        )
        .child(search(m))
        .child(filters(m));
    if let crate::ui::Load::Failed(problem) = &library.revealing {
        page = page.child(label(problem, 13., BAD).wrap());
    }
    let body = if let Some((text, tone)) = message(m) {
        label(text, 14., tone).py(18.).wrap()
    } else {
        col().max_h(MAX_HEIGHT).scroll(ScrollSpec::default()).child(
            col()
                .w_full()
                .growth(rune::GrowthSpec::default())
                .virtual_rows_version(library.shown.clone())
                .virtual_rows(
                    library.shown.len(),
                    ROW,
                    |s: &State, row| {
                        let index = s
                            .home
                            .settings_ref()
                            .and_then(|m| m.library.shown.get(row).copied())
                            .unwrap_or(row);
                        format!("skill-{index}").into()
                    },
                    skill_row,
                ),
        )
    };
    page.child(card().px(8.).key("skills-library").child(body))
}
