use super::fields::{slot, Picked, Slot, Text};
use super::{key_of, View, ViewInput};
use crate::ui::theme;
use crate::ui::tokens::{BODY, DARK, MUTED, WHITE};
use crate::ui::widgets::{c, font, label, switch, PRIMARY, SELECTED};
use crate::State;
use krad_extensions::api::view::{Choice, Element, Field, FieldKind, InputKind, Node, ViewEvent};
use krad_palette::tokens::{
    BUTTON_H, CTA_SM_H, INPUT_H, LINE_SM, RADIUS_XS, SPACE_1, SPACE_1_5, SPACE_2, SPACE_3, TEXT_SM,
    TEXT_XS,
};
use rune::{col, row, secret_input, text_input, El, Key, Tx};

const SUBMIT: &str = "Submit";
const FIELD_LINE: f32 = 0.12;
const FIELD_WASH: f32 = 0.04;
const MULTILINE_HEIGHT: f32 = 96.;

fn framed(field: El, kind: InputKind) -> El {
    let field = field.grow(1.).min_w(0.).color(c(WHITE));
    let frame = row()
        .w_full()
        .px(SPACE_2)
        .radius(RADIUS_XS)
        .fill(theme::wash().alpha(FIELD_WASH))
        .border(1., theme::wash().alpha(FIELD_LINE));
    match kind {
        InputKind::Multiline => frame
            .items_stretch()
            .py(SPACE_1_5)
            .min_h(MULTILINE_HEIGHT)
            .child(field.wrap()),
        InputKind::Text | InputKind::Secret => frame.center_y().h(INPUT_H).child(field),
    }
}

fn choice(key: String, title: &str, is_chosen: bool) -> El {
    let shown = row()
        .key(key)
        .role("radio")
        .label(title.to_owned())
        .checked(is_chosen)
        .h(CTA_SM_H)
        .px(SPACE_2)
        .center()
        .radius(RADIUS_XS)
        .focusable(true)
        .press_on_return()
        .child(label(title, TEXT_XS, if is_chosen { WHITE } else { BODY }).nowrap());
    if is_chosen {
        shown.fill(c(SELECTED))
    } else {
        shown.hover_fill(theme::wash().alpha(FIELD_WASH))
    }
}

fn labelled(title: &str, field: El) -> El {
    col()
        .w_full()
        .gap(SPACE_1)
        .child(label(title, TEXT_XS, MUTED))
        .child(field)
}

impl View {
    fn field_key(&self, slot: &Slot) -> String {
        match slot {
            Slot::Node(node) => format!("{}-field", key_of(self.id, node)),
            Slot::Field { form, field } => format!("{}-{field}", key_of(self.id, form)),
        }
    }

    fn typed_field(&self, slot: &Slot, spoken: &str, hint: Option<&str>, enter: ViewInput) -> El {
        let Some(typed) = self.fields.typed(slot) else {
            return row();
        };
        let (id, bound, kind) = (self.id, slot.clone(), typed.kind);
        let style = font(TEXT_SM, 400.).lh(LINE_SM);
        let field = match &typed.text {
            Text::Plain(edit) => {
                let field = text_input(edit, style)
                    .on_edit_opt(move |s: &mut State| s.home.extension_text(id, &bound));
                match kind {
                    InputKind::Multiline => field,
                    InputKind::Text | InputKind::Secret => {
                        field
                            .single_line()
                            .on_submit(move |s: &mut State, tx: &mut Tx| {
                                s.home.extension_input(id, enter.clone(), tx);
                            })
                    }
                }
            }
            Text::Secret(secret) => secret_input(secret, style)
                .on_secret_edit_opt(move |s: &mut State| s.home.extension_secret(id, &bound))
                .on_input_key(move |s: &mut State, event, tx| {
                    let is_enter = event.key == Key::Enter;
                    if is_enter {
                        s.home.extension_input(id, enter.clone(), tx);
                    }
                    is_enter
                }),
        };
        let field = field
            .on_input_change(move |s: &mut State, _| s.home.extension_typed(id))
            .key(self.field_key(slot))
            .label(spoken.to_owned())
            .placeholder(hint.unwrap_or_default(), c(MUTED));
        framed(field, kind)
    }

    fn choices(
        &self,
        key: &str,
        options: &[Choice],
        chosen: Option<&str>,
        input: impl Fn(&Choice) -> ViewInput,
    ) -> El {
        let id = self.id;
        let shown = options.iter().map(|option| {
            let is_chosen = chosen == Some(option.value.as_str());
            let input = input(option);
            choice(format!("{key}-{}", option.value), &option.label, is_chosen).on_press(
                move |s: &mut State, tx: &mut Tx| s.home.extension_input(id, input.clone(), tx),
            )
        });
        row()
            .role("radiogroup")
            .justify_start()
            .flex_wrap()
            .gap(SPACE_1)
            .children(shown)
    }

    fn switched(&self, key: String, title: &str, is_on: bool, input: ViewInput) -> El {
        let id = self.id;
        row()
            .key(key)
            .role("switch")
            .label(title.to_owned())
            .checked(is_on)
            .justify_start()
            .items_center()
            .gap(SPACE_2)
            .focusable(true)
            .press_on_return()
            .child(switch(is_on, true))
            .child(label(title, TEXT_SM, BODY))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.extension_input(id, input.clone(), tx);
            })
    }

    pub(super) fn control(&self, node: &Node) -> El {
        let key = key_of(self.id, &node.key);
        match &node.element {
            Element::Input {
                action,
                placeholder,
                ..
            } => {
                let spoken = placeholder.as_deref().unwrap_or(action.as_ref());
                let enter = ViewInput::Enter(node.key.clone());
                let slot = Slot::Node(node.key.clone());
                self.typed_field(&slot, spoken, placeholder.as_deref(), enter)
            }
            Element::Toggle {
                action,
                value,
                label,
            } => {
                let event = ViewEvent::Toggle {
                    action: action.clone(),
                    value: !value,
                };
                let title = label.as_deref().unwrap_or_default();
                self.switched(key, title, *value, ViewInput::Send(event))
            }
            Element::Select {
                action,
                options,
                value,
            } => self.choices(&key, options, value.as_deref(), |option| {
                ViewInput::Send(ViewEvent::Select {
                    action: action.clone(),
                    value: option.value.clone(),
                })
            }),
            _ => row(),
        }
    }

    fn form_field(&self, form: &Node, field: &Field) -> El {
        let slot = slot(&form.key, &field.key);
        let key = self.field_key(&slot);
        let submit = ViewInput::Submit(form.key.clone());
        let picked = self.fields.picked(&slot);
        match &field.kind {
            FieldKind::Text { placeholder, .. } => {
                let input = self.typed_field(&slot, &field.label, placeholder.as_deref(), submit);
                labelled(&field.label, input)
            }
            FieldKind::Number { .. } => {
                let input = self.typed_field(&slot, &field.label, None, submit);
                labelled(&field.label, input)
            }
            FieldKind::Toggle { value } => {
                let is_on = match picked {
                    Some(Picked::Toggle(is_on)) => *is_on,
                    _ => *value,
                };
                let picked = Picked::Toggle(!is_on);
                self.switched(key, &field.label, is_on, ViewInput::Pick { slot, picked })
            }
            FieldKind::Select { options, value } => {
                let chosen = match picked {
                    Some(Picked::Choice(chosen)) => Some(chosen.as_str()),
                    _ => value.as_deref(),
                };
                let choices = self.choices(&key, options, chosen, |option| ViewInput::Pick {
                    slot: slot.clone(),
                    picked: Picked::Choice(option.value.clone()),
                });
                labelled(&field.label, choices)
            }
        }
    }

    pub(super) fn form(&self, node: &Node, fields: &[Field], submit: Option<&str>) -> El {
        let (id, form) = (self.id, node.key.clone());
        let title = submit.unwrap_or(SUBMIT);
        let button = row()
            .key(format!("{}-submit", key_of(id, &node.key)))
            .role("button")
            .label(title.to_owned())
            .h(BUTTON_H)
            .px(SPACE_3)
            .center()
            .radius(RADIUS_XS)
            .fill(c(PRIMARY))
            .focusable(true)
            .press_on_return()
            .child(
                label(title, TEXT_SM, DARK)
                    .font(font(TEXT_SM, 500.))
                    .nowrap(),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.home
                    .extension_input(id, ViewInput::Submit(form.clone()), tx);
            });
        let shown = fields.iter().map(|field| {
            row()
                .key(format!("field-{}", field.key))
                .w_full()
                .child(self.form_field(node, field))
        });
        col()
            .w_full()
            .role("form")
            .gap(SPACE_3)
            .children(shown)
            .child(row().key("submit").child(button))
    }
}
