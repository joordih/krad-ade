use super::{
    ask_variants, attachments, deck, message_field, notices, overlays, palette_keys, picker,
    starting, toolbar, use_template, Intent, Kind, Model, Stage, LEAD_PROMPT, PERMISSIONS,
    REVIEW_PROMPT,
};
use crate::{
    features::chat::{Seat, SHIELD},
    ui::{
        glyphs::{Glyph, Mark},
        tokens::{button, icon, ink, keys, label, DIM, FG, PANEL, RAISED, SOFT},
    },
    State,
};
use krad_domain::{Effort, ModelOffer};
use rune::{col, row, spacer, El, ScrollSpec, TextStyle};

const WIDTH: f32 = 800.;
const SIDE_PADDING: f32 = 16.;
const HEADLINE: f32 = 20.;
const HEADLINE_LINE: f32 = 28.;
const NARROW: f32 = 480.;
const ROOMY: f32 = 620.;
const BOTTOM_SHARE: f32 = 2.;
const PILL_ALPHA: f32 = 0.06;
const NAME_WIDTH: f32 = 220.;
const NARROW_NAME_WIDTH: f32 = 96.;
const NARROW_CONTROLS: f32 = 200.;
const LEAST_NAME_WIDTH: f32 = 24.;
const MEDIUM_NAME_WIDTH: f32 = 140.;
const WIDE: f32 = 720.;
const PERMISSION_WIDTH: f32 = 130.;
const FOLDER: Mark = Mark::new(Glyph::Folder, "M2 4h4l2 2h6v7H2z");

pub(super) struct Home<'a> {
    pub(super) model: &'a Model,
    pub(super) project: &'a str,
    pub(super) offers: &'a [ModelOffer],
    pub(super) hint: Option<&'a str>,
    pub(super) pending: bool,
    pub(super) problem: Option<&'a str>,
    pub(super) connected: bool,
}

fn headline(model: &Model, project: &str) -> El {
    let text = if model.switching() {
        "Continue with another agent".to_owned()
    } else if project.is_empty() {
        "What should we work on?".to_owned()
    } else {
        format!("What should we work on in {project}?")
    };
    label(text, HEADLINE, FG)
        .font(TextStyle::new(HEADLINE, 500.).lh(HEADLINE_LINE))
        .key("new-chat-headline")
        .w_full()
        .px(SIDE_PADDING)
        .truncate_fade()
}

fn name_width(width: f32) -> f32 {
    if width < NARROW {
        (width - NARROW_CONTROLS).clamp(LEAST_NAME_WIDTH, NARROW_NAME_WIDTH)
    } else if width < WIDE {
        MEDIUM_NAME_WIDTH
    } else {
        NAME_WIDTH
    }
}

fn pill(item: El, is_open: bool) -> El {
    if is_open {
        item
    } else {
        item.fill(crate::ui::theme::wash().alpha(PILL_ALPHA))
    }
}

impl<'a> Home<'a> {
    pub(super) const fn handoff(model: &'a Model, offers: &'a [ModelOffer]) -> Self {
        Self {
            model,
            project: "",
            offers,
            hint: None,
            pending: false,
            problem: None,
            connected: true,
        }
    }
}

impl Home<'_> {
    fn model_pill(&self, width: f32) -> El {
        let model = self.model;
        let active = model.active_model(self.offers);
        let effort = model.active_effort(&model.effort_levels(self.offers));
        let agent = model.provider_name(model.harness);
        let mut value = format!("{agent} / {} / {}", active.provider, active.name);
        if let Some(effort) = effort {
            value.push_str(" / ");
            value.push_str(effort.label());
        }
        let trigger = picker::trigger(Kind::Model, value, active.row, model, self.pending)
            .child(crate::ui::provider::mark(if model.choice.is_some() {
                &active.provider
            } else {
                agent
            }))
            .child(
                label(
                    if model.choice.is_some() {
                        active.name
                    } else {
                        agent.to_owned()
                    },
                    14.,
                    FG,
                )
                .max_w(name_width(width))
                .truncate_fade(),
            )
            .children(
                effort
                    .filter(|_| width >= NARROW)
                    .map(|effort: Effort| label(effort.label(), 14., DIM).nowrap()),
            )
            .child(picker::chevron());
        pill(trigger, model.opened_from() == Some(Kind::Model))
    }

    fn permission_pill(&self, width: f32) -> El {
        let model = self.model;
        let mode = model.permission_mode;
        let name = toolbar::permission_label(mode);
        let selected = PERMISSIONS
            .iter()
            .position(|(offered, _, _)| *offered == mode)
            .unwrap_or_default();
        let trigger = picker::trigger(
            Kind::Permission,
            name.to_owned(),
            selected,
            model,
            self.pending,
        )
        .child(icon(SHIELD, 14., SOFT))
        .children((width >= ROOMY).then(|| {
            label(name, 14., SOFT)
                .max_w(PERMISSION_WIDTH)
                .truncate_fade()
        }))
        .child(picker::chevron());
        pill(trigger, model.opened_from() == Some(Kind::Permission))
    }

    fn controls(&self, width: f32) -> El {
        let model = self.model;
        let enabled = self.connected && model.can_start(self.pending) && model.picker.is_none();
        let attach = (self.connected && !model.switching())
            .then(|| pill(attachments::button(self.pending), false));
        row()
            .padding(10.)
            .gap(6.)
            .center_y()
            .children(attach)
            .child(self.model_pill(width))
            .child(self.permission_pill(width))
            .child(spacer())
            .children(
                self.connected
                    .then(|| model.voice.control(self.pending, Seat::Main)),
            )
            .child(toolbar::send_button(enabled))
    }

    pub(super) fn composer(&self, width: f32) -> El {
        let model = self.model;
        let mut face = col()
            .key("new-chat-composer")
            .padding(1.)
            .fill(ink(RAISED))
            .border(
                1.,
                crate::ui::theme::wash().alpha(if model.images.hovered { 0.5 } else { 0.12 }),
            )
            .radius(12.);
        if model.has_images() {
            face = face.child(attachments::tray(model, self.pending));
        }
        attachments::drop_target(
            face.child(message_field(model, self.pending, self.connected))
                .child(self.controls(width)),
            self.connected && !self.pending && !model.switching(),
        )
    }

    fn footer(&self, width: f32) -> El {
        let quiet = |name: &'static str| {
            button(name)
                .h(28.)
                .px(8.)
                .child(label(name, 13., DIM).nowrap())
        };
        let templates = row()
            .key("new-chat-templates")
            .center_y()
            .child(
                quiet("Lead with workers").on_press(|s: &mut State, tx: &mut rune::Tx| {
                    use_template(s, LEAD_PROMPT, tx);
                }),
            )
            .child(quiet("Variant run").on_press(ask_variants))
            .child(
                quiet("Review my diff").on_press(|s: &mut State, tx: &mut rune::Tx| {
                    use_template(s, REVIEW_PROMPT, tx);
                }),
            );
        let palette = button("Command palette")
            .h(28.)
            .px(8.)
            .child(keys(palette_keys(rune::KeyPlatform::current()), 12., DIM))
            .on_press(|s: &mut State| {
                s.home.start_chat.dismiss_picker();
                s.home.start_chat.intent = Some(Intent::Palette);
            });
        let place = row()
            .key("new-chat-project")
            .min_w(0.)
            .shrink()
            .gap(8.)
            .center_y()
            .child(icon(FOLDER, 14., DIM))
            .child(label(self.project, 13., DIM).shrink().truncate_fade());
        let line = || row().px(SIDE_PADDING).center_y().gap(8.);
        if width < ROOMY {
            return col()
                .gap(4.)
                .child(line().child(place).child(spacer()).child(palette))
                .child(row().px(8.).child(templates));
        }
        line()
            .child(place)
            .child(spacer())
            .child(templates)
            .child(palette)
    }

    fn popup(&self, stage: &Stage<'_>, width: f32) -> Option<El> {
        deck::view(self.model, self.offers, stage.beta.model_picker, width)
            .or_else(|| picker::view(self.model, self.offers, width))
    }

    pub(super) fn view(&self, stage: &Stage<'_>) -> El {
        let width = (stage.available - 2. * SIDE_PADDING).min(WIDTH);
        let mut content = col()
            .key("new-chat-content")
            .w_full()
            .max_w(WIDTH)
            .gap(12.)
            .child(headline(self.model, self.project))
            .child(self.composer(width))
            .child(if self.pending {
                starting()
            } else {
                self.footer(width)
            });
        content = notices(content, self.model, self.hint, self.problem);
        if !self.pending {
            content = overlays(content, self.model, self.popup(stage, width), width);
        }
        let games = stage
            .games
            .and_then(|arcade| arcade.stage(stage.available, stage.height));
        col()
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .radius(10.)
            .fill(ink(PANEL))
            .clip_rounded(10.)
            .scroll(ScrollSpec::default())
            .items_center()
            .children(games.map(|games| games.key("new-chat-arcade")))
            .child(spacer().key("new-chat-top"))
            .child(
                row()
                    .w_full()
                    .px(SIDE_PADDING)
                    .py(24.)
                    .justify_center()
                    .child(content.min_w(0.).shrink()),
            )
            .child(spacer().grow(BOTTOM_SHARE).key("new-chat-bottom"))
    }
}

#[cfg(test)]
mod tests;
