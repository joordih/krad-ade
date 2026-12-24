use super::{picker::Kind, Model, ERROR};
use crate::{
    runtime::model_id::CustomRule,
    ui::tokens::{button, ink, label, DIM, FG, SOFT},
    State,
};
use rune::{col, row, spacer, text_input, Color, El, Key, KeyEvent, Mods, TextStyle, Tx};

pub(super) const CUSTOM_INPUT: &str = "start-custom-model";
const HINT: &str = "start-custom-model-hint";
pub(super) const PROBLEM: &str = "start-custom-model-problem";
const BACK: &str = "Back to models";
const USE: &str = "Use model";
const TITLE: &str = "Custom model ID";
const SURFACE: u32 = 0x1c_1c1c;
const FIELD: u32 = 0x14_1414;
const EDITOR_HEIGHT: f32 = 144.;
const PADDING: f32 = 10.;
const FIELD_HEIGHT: f32 = 32.;

impl Model {
    pub(super) fn edit_custom(&mut self, row: usize, tx: &mut Tx) {
        if CustomRule::for_harness(self.harness).is_none() {
            return;
        }
        if self.custom.text.is_empty() {
            if let Some(choice) = &self.choice {
                self.custom.replace_text(choice.as_str());
            }
        }
        self.custom_problem = None;
        self.picker = Some(super::Picker {
            kind: Kind::CustomModel,
            active: row,
        });
        tx.focus(CUSTOM_INPUT, false);
    }

    pub(super) fn submit_custom(&mut self, tx: &mut Tx) {
        let Some(rule) = CustomRule::for_harness(self.harness) else {
            return;
        };
        match rule.validate(&self.custom.text) {
            Ok(id) => {
                self.selection = super::defaults::Selection::Explicit;
                self.choice = Some(id);
                self.settle(tx);
            }
            Err(problem) => self.custom_problem = Some(problem),
        }
    }

    pub(super) fn back_to_models(&mut self, tx: &mut Tx) {
        let Some(picker) = self
            .picker
            .filter(|picker| picker.kind == Kind::CustomModel)
        else {
            return;
        };
        self.forget_custom();
        self.open_picker(Kind::Model, picker.active, tx);
    }

    pub(super) fn forget_custom(&mut self) {
        self.custom.replace_text("");
        self.custom_problem = None;
    }
}

fn field(model: &Model, rule: CustomRule) -> El {
    text_input(&model.custom, TextStyle::new(14., 400.).mono().lh(20.))
        .key(CUSTOM_INPUT)
        .label(TITLE)
        .described_by(message_key(model))
        .invalid(model.custom_problem.is_some())
        .single_line()
        .on_edit(|s: &mut State| &mut s.home.start_chat.custom)
        .on_input_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            if event.mods != Mods::default() {
                return false;
            }
            match event.key {
                Key::Enter => s.home.start_chat.submit_custom(tx),
                Key::Escape => s.home.start_chat.back_to_models(tx),
                _ => {
                    s.home.start_chat.custom_problem = None;
                    return false;
                }
            }
            true
        })
        .placeholder(rule.placeholder(), ink(DIM))
        .color(ink(FG))
        .h(FIELD_HEIGHT)
        .px(10.)
        .center_y()
        .radius(6.)
        .fill(ink(FIELD))
        .border(
            1.,
            if model.custom_problem.is_some() {
                ink(ERROR)
            } else {
                crate::ui::theme::wash().alpha(0.1)
            },
        )
}

const fn message_key(model: &Model) -> &'static str {
    if model.custom_problem.is_some() {
        PROBLEM
    } else {
        HINT
    }
}

fn message(model: &Model, rule: CustomRule) -> El {
    let (text, color) = model
        .custom_problem
        .map_or((rule.hint(), DIM), |problem| (problem.message(), ERROR));
    label(text, 12., color)
        .key(message_key(model))
        .truncate_fade()
}

fn actions() -> El {
    row()
        .gap(6.)
        .center_y()
        .child(spacer())
        .child(
            button(BACK)
                .h(28.)
                .px(10.)
                .child(label("Back", 13., SOFT))
                .on_press(|s: &mut State, tx: &mut Tx| s.home.start_chat.back_to_models(tx)),
        )
        .child(
            button(USE)
                .h(28.)
                .px(10.)
                .border(1., crate::ui::theme::wash().alpha(0.12))
                .child(label(USE, 13., FG))
                .on_press(|s: &mut State, tx: &mut Tx| s.home.start_chat.submit_custom(tx)),
        )
}

pub(super) fn view(model: &Model, gap: f32, available: f32) -> Option<El> {
    let rule = CustomRule::for_harness(model.harness)?;
    let width = Kind::CustomModel.width(available);
    Some(
        col()
            .key("start-chat-picker")
            .role("dialog")
            .label(TITLE)
            .anchored_fit(
                Kind::CustomModel.trigger(),
                rune::Side::Top,
                rune::Align::Start,
                gap,
            )
            .anchored_in(crate::features::editor::CHAT_PANEL)
            .w(width)
            .h(EDITOR_HEIGHT)
            .padding(PADDING)
            .gap(8.)
            .radius(8.)
            .fill(ink(SURFACE))
            .border(1., crate::ui::theme::wash().alpha(0.1))
            .hit()
            .on_escape(|s: &mut State, tx: &mut Tx| s.home.start_chat.back_to_models(tx))
            .box_shadow(rune::Shadow {
                y: 16.,
                blur: 48.,
                spread: -6.,
                color: Color::BLACK.alpha(0.60),
                ..rune::Shadow::default()
            })
            .child(label(TITLE, 13., DIM))
            .child(field(model, rule))
            .child(message(model, rule))
            .child(actions()),
    )
}
