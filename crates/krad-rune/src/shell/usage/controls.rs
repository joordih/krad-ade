use super::{
    color, environments, label, source_name, ui, Filter, Menu, Model, SpendSource, State, Tab,
    REFRESH, REFRESH_ICON, SECONDARY, TITLE,
};
use crate::ui::theme::wash;
use krad_domain::PLAN_USAGE_HARNESSES;
use rune::{col, el, row, spacer, El, ScrollSpec};

impl Filter {
    fn key(self) -> &'static str {
        match self {
            Self::Environment => "usage-environment",
            Self::Provider => "usage-provider",
        }
    }
    fn all(self) -> &'static str {
        match self {
            Self::Environment => "All environments",
            Self::Provider => "All providers",
        }
    }
}

fn trigger(m: &Model, filter: Filter) -> El {
    let title = match filter {
        Filter::Environment => m.usage.environment.as_deref(),
        Filter::Provider => m.usage.provider.as_ref().map(source_name),
    }
    .unwrap_or_else(|| filter.all());
    row()
        .key(filter.key())
        .role("button")
        .label(title.to_owned())
        .focusable(true)
        .press_on_return()
        .expanded(m.usage.chooser == Some(filter))
        .items_center()
        .gap(5.)
        .px(10.)
        .h(30.)
        .radius(6.)
        .min_w(0.)
        .fill(wash().alpha(0.045))
        .hover_fill(color(ui::SELECTED))
        .child(label(title, ui::INK).truncate())
        .child(label("⌄", SECONDARY))
        .on_press(move |s: &mut State| s.home.usage.chooser = Some(filter))
}
fn tabs(active: Tab) -> El {
    let mut tabs = row()
        .key("usage-tabs")
        .role("tablist")
        .label("Usage metric")
        .focus_group()
        .focus_group_wrap(true)
        .no_focus_follows()
        .fill(color(ui::BACKDROP))
        .radius(8.)
        .padding(2.);
    for (name, tab) in [
        ("Limits", Tab::Limits),
        ("Tokens", Tab::Tokens),
        ("Cost", Tab::Cost),
    ] {
        let selected = active == tab;
        let mut item = el()
            .key(name)
            .label(name)
            .role("tab")
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .center()
            .h(26.)
            .px(13.)
            .radius(6.)
            .hover_fill(wash().alpha(0.06))
            .child(label(name, if selected { ui::INK } else { SECONDARY }))
            .on_press(move |s: &mut State| {
                let panel = &mut s.home.usage;
                if panel.tab != tab {
                    if tab == Tab::Limits || panel.tab == Tab::Limits {
                        panel.provider = None;
                    }
                    panel.breakdown.take();
                    panel.tab = tab;
                    s.home.place_limits();
                }
            });
        if selected {
            item = item.fill(color(ui::SELECTED));
        }
        tabs = tabs.child(item);
    }
    tabs
}
pub(super) fn header(m: &Model, width: f32) -> El {
    let filters = row()
        .items_center()
        .gap(5.)
        .min_w(0.)
        .child(trigger(m, Filter::Environment))
        .child(trigger(m, Filter::Provider));
    let mut actions = row()
        .items_center()
        .gap(5.)
        .child(
            rune::icon(crate::ui::glyphs::Glyph::Chart.or(&super::ICON), 19.)
                .color(color(ui::ONLINE)),
        )
        .child(
            rune::text(TITLE)
                .font(rune::TextStyle::new(17., 600.))
                .color(color(ui::INK)),
        )
        .child(spacer());
    if m.usage.tab != Tab::Limits
        || super::target(m)
            .and_then(|e| m.bridge.usage(&e.id))
            .is_some()
    {
        actions = actions.child(
            ui::button(REFRESH, crate::ui::glyphs::Glyph::Refresh.or(&REFRESH_ICON))
                .role("button")
                .help(REFRESH)
                .press_on_return()
                .on_press(|s: &mut State| {
                    if s.home.usage.tab == Tab::Limits {
                        s.home.bridge.refresh_usage();
                    } else {
                        s.home.usage.expires = None;
                    }
                }),
        );
    }
    actions = actions.child(
        ui::button(
            "Close usage",
            crate::ui::glyphs::Glyph::Close.or(&ui::CLOSE),
        )
        .role("button")
        .press_on_return()
        .on_press(|s: &mut State| s.home.menu = Menu::Closed),
    );
    let mut tools = if width < 620. {
        col().gap(8.)
    } else {
        row()
            .items_center()
            .child(tabs(m.usage.tab))
            .child(spacer())
    };
    if width < 620. {
        tools = tools.child(tabs(m.usage.tab));
    }
    col()
        .padding(18.)
        .gap(14.)
        .child(actions)
        .child(tools.child(filters))
}
fn option(name: &str, selected: bool) -> El {
    row()
        .key(format!("usage-option-{name}"))
        .role("menuitem")
        .focusable(true)
        .press_on_return()
        .items_center()
        .px(10.)
        .h(32.)
        .radius(6.)
        .hover_fill(color(ui::SELECTED))
        .child(label(name, ui::INK).truncate())
        .child(spacer())
        .child(label(if selected { "✓" } else { "" }, SECONDARY))
}
pub(super) fn choices(m: &Model, filter: Filter) -> El {
    let panel = &m.usage;
    let all = match filter {
        Filter::Environment => panel.environment.is_none(),
        Filter::Provider => panel.provider.is_none(),
    };
    let mut list = col()
        .key("usage-choices")
        .role("menu")
        .w(224.)
        .max_h(280.)
        .padding(5.)
        .radius(9.)
        .fill(color(ui::SURFACE))
        .border(1., wash().alpha(0.12))
        .scroll(ScrollSpec::default())
        .anchored_fit(filter.key(), rune::Side::Bottom, rune::Align::Start, 5.)
        .modal(true, |s: &mut State| s.home.usage.chooser = None)
        .child(option(filter.all(), all).on_press(move |s: &mut State| {
            let p = &mut s.home.usage;
            match filter {
                Filter::Environment => p.environment = None,
                Filter::Provider => p.provider = None,
            }
            p.breakdown.take();
            p.chooser = None;
        }));
    match filter {
        Filter::Environment => {
            for env in environments(m) {
                let id = env.id.clone();
                list = list.child(
                    option(&id, panel.environment.as_ref() == Some(&id)).on_press(
                        move |s: &mut State| {
                            s.home.usage.breakdown.take();
                            s.home.usage.environment = Some(id.clone());
                            s.home.usage.chooser = None;
                        },
                    ),
                );
            }
        }
        Filter::Provider => {
            let mut providers = Vec::new();
            if panel.tab == Tab::Limits {
                providers.extend(PLAN_USAGE_HARNESSES.map(SpendSource::Provider));
            } else if let Some(rows) = &panel.spend {
                for row in rows {
                    if !providers.contains(&row.source) {
                        providers.push(row.source);
                    }
                }
                providers.sort_by(|a, b| source_name(a).cmp(source_name(b)));
            }
            for h in providers {
                list = list.child(option(source_name(&h), panel.provider == Some(h)).on_press(
                    move |s: &mut State| {
                        s.home.usage.breakdown.take();
                        s.home.usage.provider = Some(h);
                        s.home.usage.chooser = None;
                    },
                ));
            }
        }
    }
    list
}
