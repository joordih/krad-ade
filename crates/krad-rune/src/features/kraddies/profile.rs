use super::{
    avatar_design, button, c, caption, font, has_saved_triggers, label, medium, scroll, small,
    space, Action, KraddieRecord, Model, NewKraddieForm, State, StudioForm, BAD, FG, HARNESSES,
    INSET, MANUAL_ONLY, MUTED, SELECTED, SUB, TRIGGERS_NOT_IN_RUNE,
};
use crate::ui::widgets::BODY;
use krad_domain::{BodyStyle, KraddieDesign, KraddieMood, LocalMoment, COMPASS_FILE};
use rune::{col, el, icon, row, text_input, tok::Family, Curve, Easing, El, Icon, Span};
use std::time::SystemTime;

static FORGET_ICON: Icon = Icon::svg(
    "live-kraddie-forget",
    r#"<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 4 8 8m0-8-8 8"/></svg>"#,
);

fn separator() -> El {
    el().h(1.).fill(crate::ui::theme::overlay(0xffff_ff0f))
}

fn inline_code(mut text: &str) -> (String, Vec<Span>) {
    let mut display = String::new();
    let mut spans = Vec::new();
    while let Some((before, rest)) = text.split_once('`') {
        let Some((snippet, after)) = rest.split_once('`') else {
            break;
        };
        display.push_str(before);
        if snippet.is_empty() {
            display.push_str("``");
        } else {
            let start = display.len();
            display.push_str(snippet);
            spans.push(
                Span::new(start, display.len())
                    .mono()
                    .size(13.)
                    .color(c(0xc3_d4_fd)),
            );
        }
        text = after;
    }
    display.push_str(text);
    (display, spans)
}

fn compass_editor(edit: &super::CompassEdit) -> El {
    let mut form = col()
        .w_full()
        .max_w(640.)
        .gap(10.)
        .child(
            row()
                .center_y()
                .gap(10.)
                .child(caption("Compass", 16., FG).font(font(16., 600.).lh(22.)))
                .child(small(COMPASS_FILE))
                .child(space())
                .child(
                    button("Cancel", false)
                        .h(28.)
                        .px(10.)
                        .key("compass-cancel")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.compass_edit = None),
                )
                .child(
                    button("Save", true)
                        .h(28.)
                        .px(12.)
                        .key("compass-save")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.save_compass_edit()),
                ),
        )
        .child(
            col()
                .min_h(160.)
                .radius(6.)
                .padding(12.)
                .fill(c(INSET))
                .border(1., crate::ui::theme::wash().alpha(0.08))
                .child(
                    text_input(&edit.draft, font(14., 400.).lh(22.))
                        .key("compass-input")
                        .label("Compass instructions")
                        .return_inserts_newline(true)
                        .color(c(BODY))
                        .placeholder("Point this Kraddie in the right direction…", c(MUTED))
                        .w_full()
                        .min_h(136.)
                        .on_edit_opt(|s: &mut State| {
                            s.home
                                .kraddies
                                .compass_edit
                                .as_mut()
                                .map(|current| &mut current.draft)
                        }),
                ),
        );
    if let Some(error) = &edit.error {
        form = form.child(caption(error, 13., BAD).wrap().w_full());
    }
    form
}

pub(super) fn compass(record: &KraddieRecord, m: &Model) -> El {
    let id = record.person.id();
    if let Some(edit) = m.compass_edit.as_ref().filter(|edit| edit.kraddie == id) {
        return compass_editor(edit);
    }
    let current = m.compass_for(record);
    let initial = current.as_str().to_owned();
    let edit_id = id.clone();
    let header = row()
        .center_y()
        .gap(10.)
        .child(caption("Compass", 16., FG).font(font(16., 600.).lh(22.)))
        .child(small(COMPASS_FILE))
        .child(space())
        .child(
            button("Edit", false)
                .h(28.)
                .px(10.)
                .key("compass-edit")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.home
                        .kraddies
                        .start_compass_edit(edit_id.clone(), &initial);
                }),
        );
    let mut body = col().w_full().max_w(640.).gap(10.).child(header);
    let Some(text) = current.standing() else {
        return body.child(small("No compass saved"));
    };
    let normalized = text.replace("\r\n", "\n");
    let text = normalized
        .strip_prefix("# Compass\n")
        .unwrap_or(&normalized);
    for (i, p) in text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .enumerate()
    {
        let (display, spans) = inline_code(p);
        body = body.child(
            caption(display, 14., if i == 0 { BODY } else { SUB })
                .key(format!("compass-{i}"))
                .font(font(14., 400.).lh(22.))
                .spans(spans)
                .w_full()
                .wrap()
                .selectable(true),
        );
    }
    body.child(small(COMPASS_FILE).font(font(13., 400.).lh(22.)))
}

pub(super) fn keepsakes(record: &KraddieRecord, m: &Model) -> El {
    let memory = &record.profile.mind.memory;
    if memory.is_empty() {
        return small("No keepsakes saved");
    }
    let kraddie_id = record.person.id();
    let mut rows = col().w_full().max_w(640.);
    for (i, text) in memory.lines().iter().enumerate() {
        let visible = !m.is_forgotten(&kraddie_id, i, text);
        let forget_id = kraddie_id.clone();
        let forget_text = text.clone();
        let entry = col()
            .key(format!("keepsake-{i}"))
            .animated_height(if visible { 49. } else { 0. }, crate::ui::motion::GLIDE)
            .clip_rounded(0.)
            .opacity(if visible { 1. } else { 0. })
            .opacity_motion(Curve::tween(0.09, Easing::LINEAR))
            .child(
                row()
                    .h(48.)
                    .center_y()
                    .gap(12.)
                    .child(
                        caption(text, 14., BODY)
                            .grow(1.)
                            .min_w(0.)
                            .truncate_fade()
                            .help(text.clone()),
                    )
                    .child(label("krad kraddie remember", 12., MUTED))
                    .child(
                        row()
                            .size(28., 28.)
                            .center()
                            .key(format!("forget-{i}"))
                            .label("Forget")
                            .role("button")
                            .radius(6.)
                            .hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
                            .focusable(visible)
                            .on_press(move |s: &mut State| {
                                s.home.kraddies.forget_memory(
                                    forget_id.clone(),
                                    i,
                                    forget_text.clone(),
                                );
                            })
                            .child(
                                icon(crate::ui::glyphs::Glyph::Close.or(&FORGET_ICON), 14.)
                                    .color(c(SUB)),
                            ),
                    ),
            )
            .child(separator());
        rows = rows.child(entry);
    }
    rows
}

fn written(when: SystemTime, now: LocalMoment) -> String {
    let date = now.offset.zoned(when).date_naive();
    match (now.date() - date).num_days() {
        0 => "today".into(),
        1 => "yesterday".into(),
        n @ 2..=6 => format!("{n} days ago"),
        _ => date.to_string(),
    }
}

pub(super) fn chats(record: &KraddieRecord, m: &Model) -> El {
    if record.chats.is_empty() {
        return small("No saved chat summaries");
    }
    let now = LocalMoment::utc(SystemTime::now());
    let owner = record.person.id();
    let mut rows = col().w_full().max_w(720.);
    for digest in record.chats.digests().iter().rev() {
        let key = (owner.clone(), digest.id);
        let open_owner = owner.clone();
        let expanded = m.digest.as_ref() == Some(&key);
        let mut entry = col().key(format!("digest-{}", digest.id.0)).child(
            row()
                .key(format!("chat-summary-{}", digest.id.0))
                .h(40.)
                .px(6.)
                .radius(6.)
                .center_y()
                .gap(12.)
                .focusable(true)
                .role("button")
                .label(digest.chat.title.clone())
                .hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
                .on_press(move |s: &mut State| {
                    let current = &mut s.home.kraddies.digest;
                    let opening = current.as_ref() != Some(&key);
                    *current = if opening { Some(key.clone()) } else { None };
                    if opening {
                        s.home.kraddies.queue(Action::OpenChat(open_owner.clone()));
                    }
                })
                .child(
                    caption(&digest.chat.title, 14., FG)
                        .grow(1.)
                        .min_w(0.)
                        .truncate_fade(),
                )
                .child(
                    caption(written(digest.written, now), 13., MUTED).help(format!(
                        "{} UTC",
                        krad_domain::run_stamp(digest.written, now.offset)
                    )),
                ),
        );
        if expanded {
            let jump_owner = owner.clone();
            entry = entry.child(
                col()
                    .key("chat-facts")
                    .px(6.)
                    .pb(12.)
                    .gap(8.)
                    .child(
                        caption(digest.text(), 14., SUB)
                            .font(font(14., 400.).lh(22.))
                            .w_full()
                            .wrap()
                            .selectable(true),
                    )
                    .child(
                        row().child(
                            button("Open chat", false)
                                .h(28.)
                                .px(10.)
                                .key(format!("open-digest-chat-{}", digest.id.0))
                                .focusable(true)
                                .on_press(move |s: &mut State| {
                                    s.home.kraddies.queue(Action::OpenChat(jump_owner.clone()));
                                }),
                        ),
                    ),
            );
        }
        rows = rows.child(entry.child(separator()));
    }
    rows
}

fn runs_outlook(record: &KraddieRecord) -> (String, String) {
    let detail = if has_saved_triggers(record) {
        TRIGGERS_NOT_IN_RUNE
    } else {
        ""
    };
    (MANUAL_ONLY.to_owned(), detail.to_owned())
}

fn fresh(record: &KraddieRecord, now: LocalMoment) -> (String, String) {
    let chat = record
        .chats
        .digests()
        .last()
        .filter(|d| now.offset.zoned(d.written).date_naive() == now.date());
    let run = record
        .routines
        .iter()
        .filter_map(|r| Some((r.automation.name.as_str(), r.history.latest()?)))
        .max_by_key(|(_, run)| run.started)
        .filter(|(_, r)| now.offset.zoned(r.started).date_naive() == now.date());
    if let Some(chat) = chat.filter(|c| run.is_none_or(|(_, r)| c.written >= r.started)) {
        return (
            chat.chat.title.clone(),
            chat.facts.first().cloned().unwrap_or_default(),
        );
    }
    run.map_or_else(
        || ("No updates today".into(), String::new()),
        |(name, r)| (name.to_owned(), r.outcome.label().to_owned()),
    )
}

pub(super) fn facts(record: &KraddieRecord, now: LocalMoment, width: f32) -> El {
    let day = record.profile.activity.day(now.date());
    let count = if day.runs == 1 {
        "1 run".into()
    } else {
        format!("{} runs", day.runs)
    };
    let daily = (
        count,
        format!("{} lines · {}", day.lines_changed(), day.cost()),
    );
    let compact = width < 530.;
    let mut cards = if compact { col() } else { row() }.mt(24.).gap(24.);
    for (topic, (title, detail)) in [
        ("Day so far", daily),
        ("Runs", runs_outlook(record)),
        ("Fresh from today", fresh(record, now)),
    ] {
        let mut card = col().key(topic);
        if !compact {
            card = card.w(0.).grow(1.).min_w(0.);
        }
        let value = if topic == "Day so far" {
            caption(title, 20., FG)
                .font(font(20., 400.).family(Family::Mono).lh(26.))
                .help(format!("{} tokens · UTC", day.tokens()))
        } else {
            caption(&title, 14., BODY).help(title).truncate_fade()
        };
        card = card.child(small(topic).mb(6.)).child(value);
        if !detail.is_empty() {
            card = card.child(caption(&detail, 13., SUB).help(detail).truncate_fade());
        }
        cards = cards.child(card);
    }
    cards
}

fn chip(title: &'static str, active: bool) -> El {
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
        .label(title)
        .child(label(title, 12., if active { FG } else { SUB }))
}

fn harness_row(selected: krad_domain::AgentPreset, prefix: &'static str, is_studio: bool) -> El {
    let mut picks = row().gap(6.);
    for harness in HARNESSES {
        picks = picks.child(
            chip(harness.display_name(), selected == harness)
                .key(format!("{prefix}-harness-{}", harness.display_name()))
                .on_press(move |s: &mut State| {
                    if is_studio {
                        if let Some(form) = &mut s.home.kraddies.studio {
                            form.harness = harness;
                        }
                    } else if let Some(form) = &mut s.home.kraddies.creating_kraddie {
                        form.harness = harness;
                    }
                }),
        );
    }
    picks
}

fn style_row(selected: BodyStyle, prefix: &'static str, is_studio: bool) -> El {
    let mut picks = row().gap(6.);
    for style in BodyStyle::ALL {
        picks = picks.child(
            chip(style.label(), selected == style)
                .key(format!("{prefix}-style-{}", style.label()))
                .on_press(move |s: &mut State| {
                    if is_studio {
                        if let Some(form) = &mut s.home.kraddies.studio {
                            form.style = style;
                        }
                    } else if let Some(form) = &mut s.home.kraddies.creating_kraddie {
                        form.style = style;
                    }
                }),
        );
    }
    picks
}

pub(super) fn studio_panel(form: &StudioForm, profile: &super::Profile) -> El {
    let mut card = col()
        .key("studio-panel")
        .w_full()
        .max_w(640.)
        .padding(16.)
        .gap(12.)
        .radius(10.)
        .fill(c(0x1a_1a_1a))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .child(
            row()
                .center_y()
                .gap(10.)
                .child(medium("Studio"))
                .child(space())
                .child(
                    button("Cancel", false)
                        .h(28.)
                        .px(10.)
                        .key("studio-cancel")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.studio = None),
                )
                .child(
                    button("Save", true)
                        .h(28.)
                        .px(12.)
                        .key("studio-save")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.save_studio()),
                ),
        )
        .child(
            col().gap(4.).child(small("Name")).child(
                text_input(&form.name, font(14., 400.))
                    .key("studio-name")
                    .label("Kraddie name")
                    .single_line()
                    .h(34.)
                    .px(10.)
                    .radius(6.)
                    .fill(c(INSET))
                    .border(1., crate::ui::theme::wash().alpha(0.08))
                    .color(c(FG))
                    .on_edit_opt(|s: &mut State| {
                        s.home.kraddies.studio.as_mut().map(|f| &mut f.name)
                    }),
            ),
        )
        .child(super::project::picker(
            profile,
            super::project::Form::Studio,
            form.original.workspace.as_ref(),
        ))
        .child(col().gap(4.).child(small("Harness")).child(harness_row(
            form.harness,
            "studio",
            true,
        )))
        .child(
            col()
                .gap(4.)
                .child(small("Appearance"))
                .child(style_row(form.style, "studio", true)),
        )
        .child(
            col().gap(4.).child(small("Bio / Compass")).child(
                text_input(&form.bio, font(13., 400.).lh(20.))
                    .key("studio-bio")
                    .label("Kraddie bio")
                    .return_inserts_newline(true)
                    .min_h(64.)
                    .padding(10.)
                    .radius(6.)
                    .fill(c(INSET))
                    .border(1., crate::ui::theme::wash().alpha(0.08))
                    .color(c(BODY))
                    .placeholder("Short compass or role note…", c(MUTED))
                    .on_edit_opt(|s: &mut State| {
                        s.home.kraddies.studio.as_mut().map(|f| &mut f.bio)
                    }),
            ),
        );
    if let Some(error) = &form.error {
        card = card.child(caption(error, 13., BAD).wrap().w_full());
    }
    card
}

pub(super) fn new_kraddie_panel(form: &NewKraddieForm, profile: &super::Profile) -> El {
    let preview = KraddieDesign::kraddie(form.style);
    let mut inner = col()
        .key("new-kraddie-form")
        .w_full()
        .max_w(520.)
        .gap(16.)
        .child(
            row()
                .center_y()
                .gap(16.)
                .child(avatar_design(&preview, KraddieMood::Idle, 72.))
                .child(
                    col()
                        .gap(4.)
                        .child(caption("New Kraddie", 20., FG).font(font(20., 600.).lh(26.)))
                        .child(small("Give this companion a name, harness, and shape.")),
                ),
        )
        .child(
            col().gap(6.).child(small("Name")).child(
                text_input(&form.name, font(14., 400.))
                    .key("new-kraddie-name")
                    .label("New Kraddie name")
                    .single_line()
                    .h(36.)
                    .px(12.)
                    .radius(6.)
                    .fill(c(INSET))
                    .border(1., crate::ui::theme::wash().alpha(0.1))
                    .color(c(FG))
                    .placeholder("e.g. Bolt", c(MUTED))
                    .on_edit_opt(|s: &mut State| {
                        s.home
                            .kraddies
                            .creating_kraddie
                            .as_mut()
                            .map(|f| &mut f.name)
                    }),
            ),
        )
        .child(super::project::picker(
            profile,
            super::project::Form::Create,
            form.workspace.as_ref(),
        ))
        .child(col().gap(6.).child(small("Harness")).child(harness_row(
            form.harness,
            "create",
            false,
        )))
        .child(
            col()
                .gap(6.)
                .child(small("Body style"))
                .child(style_row(form.style, "create", false)),
        )
        .child(
            row()
                .gap(8.)
                .mt(4.)
                .child(
                    button("Create Kraddie", true)
                        .key("create-kraddie-submit")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.submit_new_kraddie()),
                )
                .child(
                    button("Cancel", false)
                        .key("create-kraddie-cancel")
                        .focusable(true)
                        .on_press(|s: &mut State| s.home.kraddies.creating_kraddie = None),
                ),
        );
    if let Some(error) = &form.error {
        inner = inner.child(caption(error, 13., BAD).wrap().w_full());
    }
    scroll().px(40.).py(32.).child(inner)
}
