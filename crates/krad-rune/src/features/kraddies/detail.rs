use super::{
    avatar, caption, kraddie_routines, mood, profile, scroll, Action, Model, RoundStatus, HEAT,
};
use crate::{
    runtime::profile::{KraddieRecord, Profile},
    ui::widgets::{
        box_el, button, c, font, index, label, line, medium, small, space, FG, INSET, MUTED,
        SELECTED, SETTLE, SUB,
    },
    State,
};
use krad_domain::{HeatMap, HeatMetric, KraddieCompass, LocalMoment};
use rune::{col, el, row, El};
use std::time::SystemTime;

fn hero_meta(record: &KraddieRecord, records: &[KraddieRecord]) -> El {
    let person = &record.person;
    let mut harness = person.harness.display_name().to_owned();
    if let Some(model) = &person.model {
        harness.push_str(" · ");
        harness.push_str(&krad_domain::model_label(model.as_str()));
    }
    if let Some(effort) = person.settings.effort {
        harness.push_str(" · ");
        harness.push_str(&effort.label().to_lowercase());
    }
    let mut info = row().mt(4.).gap(16.).child(
        caption(harness, 13., MUTED)
            .min_w(0.)
            .shrink()
            .truncate_fade(),
    );
    if !person.settings.reads.is_empty() {
        let names = person
            .settings
            .reads
            .iter()
            .map(|id| {
                records
                    .iter()
                    .find(|other| other.person.id() == *id)
                    .map_or_else(|| id.as_str(), |other| other.person.name.as_str())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let reads = format!("Reads memory of {names}");
        info = info.child(
            caption(&reads, 13., MUTED)
                .help(reads)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        );
    }
    info
}

fn hero_subtitle(record: &KraddieRecord, compass: &KraddieCompass) -> String {
    if !record.person.switch.is_on() {
        return "Off · Paused".to_owned();
    }
    if let Some(standing) = compass.standing() {
        let trimmed = standing.replace("\r\n", "\n");
        let body = trimmed.strip_prefix("# Compass\n").unwrap_or(&trimmed);
        if let Some(line) = body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
        {
            return line.to_owned();
        }
    }
    let state = mood(record).label();
    record.person.workspace.as_ref().map_or_else(
        || format!("{state} · No workspace assigned"),
        |w| {
            format!(
                "{state} · {} · {}",
                w.environment.as_str(),
                w.repo.display()
            )
        },
    )
}

fn hero_actions(m: &Model, record: &KraddieRecord) -> El {
    let chat_id = record.person.id();
    let run_id = record.person.id();
    let person = record.person.clone();
    let compass = m.compass_for(record).clone();
    let outcome = m.rounds.get(&run_id);
    let mut rounds = button("Run Rounds now", false)
        .key("hero-run-rounds")
        .help("Review this project in Plan mode")
        .focusable(true);
    if matches!(outcome, Some(RoundStatus::Run(run)) if run.is_live()) {
        rounds = rounds.opacity(0.55).focusable(false);
    } else {
        rounds = rounds.on_press(move |s: &mut State| {
            s.home.kraddies.queue(Action::RunRounds(run_id.clone()));
        });
    }
    row()
        .key("profile-actions")
        .gap(6.)
        .mt(8.)
        .child(
            button("New chat", true)
                .key("hero-new-chat")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home.kraddies.queue(Action::OpenChat(chat_id.clone()));
                }),
        )
        .child(
            button("Studio", false)
                .key("hero-studio")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home.kraddies.toggle_studio(&person, &compass);
                }),
        )
        .child(rounds)
}

fn hero(m: &Model, record: &KraddieRecord, pad: f32, records: &[KraddieRecord]) -> El {
    let person = &record.person;
    let subtitle = hero_subtitle(record, m.compass_for(record));
    let mut details = col()
        .gap(8.)
        .grow(1.)
        .min_w(0.)
        .child(
            caption(person.name.as_str(), 22., FG)
                .font(font(22., 600.).lh(28.))
                .truncate_fade(),
        )
        .child(caption(&subtitle, 14., SUB).help(subtitle).truncate_fade())
        .child(hero_meta(record, records))
        .child(hero_actions(m, record));
    if let Some(outcome) = m.rounds.get(&person.id()) {
        details = details.child(
            caption(format!("Rounds · {}", outcome.label()), 13., SUB)
                .key("rounds-result")
                .role("status")
                .truncate_fade(),
        );
    }
    row()
        .h(220.)
        .gradient(c(0x1a_1a_1a), c(0x0016_1616))
        .px(pad)
        .center_y()
        .gap(pad.min(32.))
        .child(
            avatar(record, if pad < 40. { 72. } else { 144. }).sequence(crate::ui::motion::bob()),
        )
        .child(details)
}

fn tabs(m: &Model, width: f32, pad: f32) -> El {
    let size = ((width - 8.) / 5.).min(112.);
    let mut tabs = row().px(pad).gap(2.).mb(12.).child(
        el().key("live-profile-tab")
            .size(size, 30.)
            .radius(6.)
            .fill(c(SELECTED))
            .absolute(pad + (size + 2.) * f32::from(index(m.tab)), 0.)
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (i, name) in [
        "At a glance",
        "Compass",
        "Keepsakes",
        "Automations",
        "Chats",
    ]
    .into_iter()
    .enumerate()
    {
        tabs = tabs.child(
            row()
                .key(format!("profile-{name}"))
                .size(size, 30.)
                .center()
                .focusable(true)
                .on_press(move |s: &mut State| s.home.kraddies.tab = i)
                .child(
                    label(
                        name,
                        if size < 90. { 11. } else { 13. },
                        if i == m.tab { FG } else { SUB },
                    )
                    .truncate_fade(),
                ),
        );
    }
    tabs
}

fn trail(record: &KraddieRecord, metric: HeatMetric, width: f32) -> El {
    let now = LocalMoment::utc(SystemTime::now());
    let today = now.date();
    let activity = &record.profile.activity;
    let map = HeatMap::build(activity, today, metric);
    let active = HeatMetric::ALL
        .iter()
        .position(|choice| *choice == metric)
        .unwrap_or_default();
    let mut filter = row().gap(2.).padding(2.).radius(6.).fill(c(INSET)).child(
        el().key("trail-metric")
            .size(64., 24.)
            .radius(4.)
            .fill(c(0x2e_2e_2e))
            .absolute(2. + 66. * f32::from(index(active)), 2.)
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (choice, name) in HeatMetric::ALL
        .into_iter()
        .zip(["Runs", "Lines", "Tokens", "Cost"])
    {
        let tab = row().size(64., 24.).center().radius(4.);
        filter = filter.child(
            tab.key(name)
                .focusable(true)
                .on_press(move |s: &mut State| s.home.kraddies.metric = choice)
                .child(label(name, 12., if choice == metric { FG } else { MUTED })),
        );
    }
    let size = (width / f32::from(index(map.weeks.len())) - 3.).clamp(2., 12.);
    let mut graph = row().gap(3.).mt(12.);
    for week in map.weeks {
        let mut days = col().gap(3.);
        for cell in week {
            days = days.child(cell.map_or_else(
                || el().size(size, size),
                |cell| {
                    box_el(size, 3., HEAT[cell.level.index()])
                        .key(cell.date.to_string())
                        .motion(SETTLE)
                        .help(format!(
                            "{} · {} runs · {} lines · {} tokens · {}",
                            cell.date,
                            cell.day.runs,
                            cell.day.lines_changed(),
                            cell.day.tokens(),
                            cell.day.cost()
                        ))
                },
            ));
        }
        graph = graph.child(days);
    }
    col()
        .child(
            row()
                .h(28.)
                .gap(12.)
                .center_y()
                .child(medium("Trail"))
                .child(if width < 460. {
                    el()
                } else {
                    small("last six months")
                })
                .child(space())
                .child(filter),
        )
        .child(graph)
        .child(profile::facts(record, now, width))
}

pub(super) fn detail(m: &Model, record: &KraddieRecord, width: f32, p: &Profile) -> El {
    let records = m.records(p);
    let pad = if width < 650. { 14. } else { 40. };
    let inner_width = width - pad * 2.;
    let pane = col()
        .key(format!("kraddie-{}", record.person.id()))
        .grow(1.)
        .min_h(0.)
        .h_full()
        .child(hero(m, record, pad, records));
    if let Some(form) = m
        .studio
        .as_ref()
        .filter(|form| form.original.id() == record.person.id())
    {
        return pane.child(
            scroll()
                .key("kraddie-studio-container")
                .px(pad)
                .pb(12.)
                .child(profile::studio_panel(form, p)),
        );
    }
    let body = match m.tab {
        0 => trail(record, m.metric, inner_width),
        1 => profile::compass(record, m),
        2 => profile::keepsakes(record, m),
        3 => kraddie_routines(record),
        _ => profile::chats(record, m),
    };
    pane.child(tabs(m, inner_width, pad))
        .child(line())
        .child(crate::ui::motion::profile_tab(
            scroll().key(format!("profile-scroll-{}", m.tab)).child(
                col()
                    .key(format!("profile-content-{}", m.tab))
                    .px(pad)
                    .py(20.)
                    .child(body),
            ),
        ))
}
