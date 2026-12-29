use super::{format::badge_letter, ghost_button, Model};
use crate::{
    runtime::bridge::Bridge,
    runtime::model_id::{CustomProblem, CustomRule},
    runtime::profile::Environment,
    ui::field::growing,
    ui::widgets::{c, font, hair, label, strip, DARK, GOLD, MUTED, SUB, WHITE},
    State,
};
use krad_domain::{AgentPreset, ModelId, ModelOffer};
use rune::{col, text_input, El, ScrollSpec, TextEdit};

const LIST_HEIGHT: f32 = 156.;
const NAME_WIDTH: f32 = 128.;
const FIELD_HEIGHT: f32 = 32.;
const TEXT_PADDING: f32 = 6.;

pub(super) struct Attempt {
    pub(super) id: usize,
    pub(super) harness: AgentPreset,
    input: TextEdit,
    pub(super) instruction: TextEdit,
}

impl Attempt {
    pub(super) fn new(id: usize, harness: AgentPreset) -> Self {
        Self {
            id,
            harness,
            input: TextEdit::new(""),
            instruction: TextEdit::new(""),
        }
    }

    pub(super) fn model(&self) -> Result<Option<ModelId>, CustomProblem> {
        if self.input.text.trim().is_empty() {
            return Ok(None);
        }
        CustomRule::for_harness(self.harness)
            .ok_or(CustomProblem::Invalid)?
            .validate(&self.input.text)
            .map(Some)
    }
}

impl Model {
    pub(crate) fn begin(&mut self, prompt: &str) {
        self.launching = true;
        self.picker = None;
        if self.draft.text.trim().is_empty() {
            self.draft = TextEdit::new(prompt);
        }
    }

    pub(crate) fn listing(&self, env: &Environment) -> Option<AgentPreset> {
        self.picker
            .filter(|_| self.launching || self.runs(env).all().is_empty())
            .and_then(|id| self.attempts.iter().find(|item| item.id == id))
            .map(|item| item.harness)
    }

    fn choose(&mut self, attempt: usize, value: &str) {
        if let Some(item) = self.attempts.iter_mut().find(|item| item.id == attempt) {
            item.input.replace_text_recorded(value);
        }
        self.picker = None;
    }
}

fn choice(item: &Attempt, index: usize, title: &str, value: &str) -> El {
    let attempt = item.id;
    let selected = item.input.text.trim() == value;
    let id = value.to_owned();
    strip(8.)
        .key(format!("attempt-{attempt}-offer-{index}"))
        .role("button")
        .label(title)
        .focusable(true)
        .w_full()
        .h(30.)
        .px(8.)
        .radius(5.)
        .hover(hair())
        .child(label(if selected { "✓" } else { "" }, 13., WHITE).w(14.))
        .child(label(title, 13., WHITE).min_w(0.).shrink().truncate_fade())
        .child(
            label(if value == title { "" } else { value }, 12., MUTED)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            s.home.variants.choose(attempt, &id);
            tx.focus(format!("attempt-{attempt}-model"), false);
        })
}

fn choices(item: &Attempt, offers: &[ModelOffer], hint: Option<&str>) -> El {
    let mut list = col()
        .w_full()
        .max_h(LIST_HEIGHT)
        .scroll(ScrollSpec::default())
        .key(format!("attempt-{}-offers", item.id))
        .child(choice(item, 0, "Harness default", ""));
    for (index, offer) in offers.iter().enumerate() {
        if CustomRule::for_harness(item.harness)
            .is_none_or(|rule| rule.validate(&offer.value).is_err())
        {
            continue;
        }
        let title = if offer.name.trim().is_empty() {
            &offer.value
        } else {
            &offer.name
        };
        list = list.child(choice(item, index + 1, title, &offer.value));
    }
    if let Some(message) = hint {
        list = list.child(label(message, 12., MUTED).wrap().w_full());
    }
    list
}

fn instruction(item: &Attempt, badge: &str) -> El {
    let id = item.id;
    growing(
        text_input(&item.instruction, font(13., 400.))
            .key(format!("attempt-{id}-instruction"))
            .label(format!("Extra instruction for attempt {badge}"))
            .placeholder(format!("Instruction for {badge} only (optional)"), c(MUTED))
            .color(c(WHITE))
            .px(8.)
            .pb(TEXT_PADDING)
            .on_edit_opt(move |s: &mut State| {
                let item = s
                    .home
                    .variants
                    .attempts
                    .iter_mut()
                    .find(|item| item.id == id)?;
                Some(&mut item.instruction)
            }),
        FIELD_HEIGHT,
        TEXT_PADDING,
    )
    .radius(6.)
    .fill(c(DARK))
    .border(1., hair())
}

pub(super) fn fields(model: &Model, bridge: &Bridge, local: bool) -> El {
    let mut fields = col().gap(6.).w_full();
    for (index, item) in model.attempts.iter().enumerate() {
        let harness = item.harness;
        let attempt = item.id;
        let badge = badge_letter(index);
        let key = format!("attempt-{attempt}");
        let expanded = model.picker == Some(attempt);
        let placeholder = match CustomRule::for_harness(harness) {
            Some(CustomRule::ProviderQualified) => "Default or provider/model",
            _ => "Default or model ID",
        };
        let input = text_input(&item.input, font(13., 400.))
            .key(format!("{key}-model"))
            .label(format!("{badge} · {} model", harness.display_name()))
            .single_line()
            .placeholder(placeholder, c(MUTED))
            .color(c(WHITE))
            .grow(1.)
            .min_w(0.)
            .h(FIELD_HEIGHT)
            .px(8.)
            .pt(TEXT_PADDING)
            .radius(6.)
            .fill(c(DARK))
            .border(1., hair())
            .on_edit_opt(move |s: &mut State| {
                let item = s
                    .home
                    .variants
                    .attempts
                    .iter_mut()
                    .find(|item| item.id == attempt)?;
                Some(&mut item.input)
            });
        let mut row = strip(8.)
            .w_full()
            .child(label(&format!("{badge} · {}", harness.display_name()), 13., SUB).w(NAME_WIDTH))
            .child(input);
        if local {
            row = row.child(
                ghost_button(
                    if expanded { "Close" } else { "Models" },
                    &format!("{key}-list"),
                )
                .expanded(expanded)
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    s.home.variants.picker = (!expanded).then_some(attempt);
                    if !expanded {
                        tx.scroll_center_unless_visible_in_instant(
                            super::launcher::FORM,
                            format!("attempt-{attempt}-offers"),
                        );
                        tx.focus(format!("attempt-{attempt}-offer-0"), false);
                    }
                }),
            );
        }
        let mut group = col().key(key.clone()).gap(5.).w_full().child(
            row.child(
                ghost_button("×", &format!("{key}-remove"))
                    .label(format!("Remove attempt {}", index + 1))
                    .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                        tx.instant();
                        s.home.variants.remove_attempt(attempt);
                    }),
            ),
        );
        group = group.child(instruction(item, &badge));
        if let Err(problem) = item.model() {
            group = group.child(label(problem.message(), 12., GOLD).key(format!("{key}-error")));
        }
        if local && expanded {
            group = group.child(choices(
                item,
                bridge.local_models(harness),
                bridge.local_model_listing(harness).hint(),
            ));
        }
        fields = fields.child(group);
    }
    fields
}
