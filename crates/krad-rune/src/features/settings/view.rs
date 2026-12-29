use super::{
    card, divider, edit_settings, gateway,
    harnesses::{gateway_status, harnesses_view},
    heading_block,
    preferences::{appearance_view, notifications_view},
    setting_row, status_bar,
    summaries::Category,
    Control, Model, APPEARANCE, BACK, CHEVRON, CONTENT, GATEWAY, GUTTER, HARNESSES, HOVER,
    INPUT_BORDER, NOTIFICATIONS, SIDEBAR,
};
use crate::{
    ui::widgets::{button, dot, switch, MUTED, SELECTED, SUB},
    ui::widgets::{c, clipped_panel as panel, font, label, strip, BODY, WHITE},
    ui::SEARCH,
    State,
};
use rune::{col, el, icon, row, text_input, El, ScrollSpec};

const ITEM_HEIGHT: f32 = 32.;
const CATEGORY_HEIGHT: f32 = 24.;
const CATEGORY_GAP: f32 = 12.;

fn search(m: &Model) -> El {
    strip(8.)
        .h(36.)
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .px(10.)
        .mb(12.)
        .child(icon(crate::ui::glyphs::Glyph::Search.or(&SEARCH), 14.).color(c(MUTED)))
        .child(
            text_input(&m.query, font(14., 400.))
                .key("settings-search")
                .label("Search settings")
                .single_line()
                .grow(1.)
                .color(c(WHITE))
                .placeholder("Search settings", c(MUTED))
                .on_edit_opt(|s: &mut State| s.home.settings_mut().map(|m| &mut m.query))
                .on_input_change(|s: &mut State, _| edit_settings(s, Model::section_changed)),
        )
}

pub(super) fn visible(m: &Model) -> Vec<usize> {
    let query = m.query.text.trim().to_lowercase();
    m.sections
        .iter()
        .enumerate()
        .filter(|(index, section)| {
            section.name.to_lowercase().contains(&query)
                || (*index == super::EXTENSIONS
                    && m.settings
                        .extensions
                        .iter()
                        .any(|entry| entry.id.as_ref().contains(&query)))
                || section.subtitle.to_lowercase().contains(&query)
                || section.rows.iter().any(|row| {
                    row.title.to_lowercase().contains(&query)
                        || row.detail.to_lowercase().contains(&query)
                })
        })
        .map(|(i, _)| i)
        .collect()
}

fn category_heading(category: Category) -> El {
    strip(0.)
        .key(format!("settings-category-{}", category.label()))
        .h(CATEGORY_HEIGHT)
        .px(10.)
        .child(label(category.label(), 12., MUTED))
}

fn sidebar(m: &Model, indices: &[usize], active: Option<usize>) -> El {
    let back = strip(8.)
        .h(32.)
        .px(8.)
        .mb(20.)
        .key("back-to-app")
        .label("Back to app")
        .role("button")
        .focusable(true)
        .hover_fill(crate::ui::theme::overlay(HOVER))
        .radius(6.)
        .child(icon(crate::ui::glyphs::Glyph::ArrowLeft.or(&BACK), 16.).color(c(SUB)))
        .child(label("Back to app", 14., SUB))
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.home.leave_settings(tx));
    let mut top = 0.;
    let mut shown = None;
    let mut active_top = None;
    let mut rows = Vec::with_capacity(indices.len());
    for &index in indices {
        let category = m.sections[index].category;
        let opens = (shown != Some(category)).then_some(category);
        if opens.is_some() {
            if shown.is_some() {
                top += CATEGORY_GAP;
            }
            top += CATEGORY_HEIGHT;
        }
        if active == Some(index) {
            active_top = Some(top);
        }
        rows.push((index, opens));
        shown = Some(category);
        top += ITEM_HEIGHT;
    }
    let mut entries = col()
        .key("settings-sections")
        .w(SIDEBAR)
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default());
    if let Some(y) = active_top {
        entries = entries.child(
            el().size(SIDEBAR, ITEM_HEIGHT)
                .absolute(0., y)
                .radius(6.)
                .fill(c(SELECTED))
                .key("settings-highlight")
                .frame_motion(crate::ui::motion::SNAP),
        );
    }
    for (position, (index, opens)) in rows.into_iter().enumerate() {
        if let Some(category) = opens {
            let gap = if position == 0 { 0. } else { CATEGORY_GAP };
            entries = entries.child(category_heading(category).mt(gap));
        }
        let name = m.sections[index].name;
        let is_active = active == Some(index);
        let mut item = strip(0.)
            .key(name)
            .label(name)
            .focusable(true)
            .h(ITEM_HEIGHT)
            .px(10.)
            .radius(6.)
            .on_press(move |s: &mut State| {
                edit_settings(s, |model| model.select(index));
            });
        if !is_active {
            item = item.hover_fill(crate::ui::theme::overlay(HOVER));
        }
        entries = entries.child(item.child(label(name, 13.5, if is_active { WHITE } else { SUB })));
    }
    col()
        .w(SIDEBAR)
        .grow(1.)
        .min_h(0.)
        .child(back)
        .child(search(m))
        .child(entries)
}

fn standard_section_view(m: &Model, section_index: usize) -> El {
    let section = &m.sections[section_index];
    let mut group = card();
    for (row_index, item) in section.rows.iter().enumerate() {
        if row_index > 0 {
            group = group.child(divider());
        }
        let key = format!("sec-{section_index}-row-{row_index}");
        let control = match item.control {
            Control::ReadOnly => label(&item.value, 14., BODY).max_w(262.).wrap(),
            Control::Toggle { on, action } => switch(on, false)
                .role("switch")
                .checked(on)
                .label(item.title)
                .key(key)
                .focusable(true)
                .on_press(move |s: &mut State| edit_settings(s, |model| model.mutate(action))),
            Control::Cycle { action } => strip(8.)
                .h(32.)
                .px(10.)
                .radius(6.)
                .key(key)
                .label(item.title)
                .role("button")
                .focusable(true)
                .hover_fill(crate::ui::theme::overlay(HOVER))
                .on_press(move |s: &mut State| edit_settings(s, |model| model.mutate(action)))
                .child(label(&item.value, 14., WHITE))
                .child(
                    icon(crate::ui::glyphs::Glyph::ChevronDown.or(&CHEVRON), 12.).color(c(MUTED)),
                ),
            Control::DefaultHarness => {
                group = group.child(super::defaults::harness_row(m, item.title, item.detail));
                continue;
            }
            Control::GatewayCheck => {
                let status = gateway_status(m);
                let mut bar = strip(12.).child(
                    strip(6.)
                        .child(dot(status.dot_color))
                        .child(label(status.state, 13., SUB)),
                );
                if status.action.is_some() {
                    bar = bar.child(
                        button("Check", false)
                            .h(30.)
                            .key(key)
                            .label("Check")
                            .role("button")
                            .focusable(true)
                            .on_press(|s: &mut State| {
                                edit_settings(s, Model::request_gateway_check);
                            }),
                    );
                }
                bar
            }
        };
        group = group.child(setting_row(item.title, item.detail, control));
    }
    col()
        .grow(1.)
        .min_w(0.)
        .child(heading_block(section.name, section.subtitle))
        .child(group)
}

pub(crate) fn view(m: &Model) -> El {
    let indices = visible(m);
    let active = m.active_section(&indices);
    let content = match active {
        None => col()
            .grow(1.)
            .min_w(0.)
            .child(label("No matching settings", 14., MUTED)),
        Some(super::TERMINAL) => super::preferences::terminal_view(m),
        Some(NOTIFICATIONS) => notifications_view(m),
        Some(APPEARANCE) => appearance_view(m),
        Some(HARNESSES) => harnesses_view(m),
        Some(GATEWAY) => standard_section_view(m, GATEWAY)
            .gap(16.)
            .children(super::windows::view(m))
            .children(gateway::choices(m)),
        Some(super::MCP_SERVERS) => standard_section_view(m, super::MCP_SERVERS)
            .gap(16.)
            .child(super::mcp::view(m)),
        Some(super::KRAD_CONNECT) => super::connect::view(m),
        Some(super::CLOUD_RUNNERS) => standard_section_view(m, super::CLOUD_RUNNERS)
            .gap(16.)
            .child(super::runners::view(m)),
        Some(super::SKILLS) => super::skills::view(m),
        Some(super::EXTENSIONS) if super::extensions::is_managing(m) => {
            let section = &m.sections[super::EXTENSIONS];
            col()
                .grow(1.)
                .min_w(0.)
                .child(heading_block(section.name, section.subtitle))
                .child(super::extensions::view(m))
        }
        Some(super::EXTENSIONS) => standard_section_view(m, super::EXTENSIONS)
            .gap(16.)
            .child(super::extensions::view(m)),
        Some(index) => standard_section_view(m, index),
    };
    let section_key = active.map_or_else(
        || "settings-empty".to_owned(),
        |id| format!("settings-section-{id}"),
    );
    panel()
        .grow(1.)
        .h_full()
        .min_w(0.)
        .min_h(0.)
        .px(20.)
        .items_center()
        .child(
            row()
                .w_full()
                .max_w(SIDEBAR + CONTENT + GUTTER)
                .h_full()
                .min_h(0.)
                .gap(GUTTER)
                .child(col().w(SIDEBAR).py(40.).child(sidebar(m, &indices, active)))
                .child(
                    col()
                        .key(section_key)
                        .grow(1.)
                        .min_w(0.)
                        .min_h(0.)
                        .h_full()
                        .scroll(ScrollSpec::default())
                        .py(40.)
                        .child(status_bar(m))
                        .child(content.key("settings-content")),
                ),
        )
}
