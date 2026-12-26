use super::{DRAFT, PERMISSIONS};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::effort::slider::{Slide, Slider},
    ui::tokens::{icon, ink, label, DIM, FG, SOFT},
    State,
};
use krad_domain::{AgentPreset, Effort, ModelId, PermissionMode};
use rune::{col, row, spacer, Color, El, FocusGroupMove, HasPopup, Key, KeyEvent, ScrollSpec, Tx};

const SURFACE: u32 = 0x1c_1c1c;
const SELECTION: u32 = 0x2e_2e2e;
const ROW_HEIGHT: f32 = 32.;
const PADDING: f32 = 5.;
const MAX_VISIBLE: usize = 8;
pub(super) const GAP: f32 = 6.;
const EFFORT_TRACK: &str = "start-effort-track";
const CHECK: &str = "✓";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Harness,
    Model,
    CustomModel,
    Effort,
    Permission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Picker {
    pub(super) kind: Kind,
    pub(super) active: usize,
}

impl Kind {
    pub(super) const fn owner(self) -> Self {
        match self {
            Self::CustomModel => Self::Model,
            Self::Harness | Self::Model | Self::Effort | Self::Permission => self,
        }
    }

    pub(super) const fn trigger(self) -> &'static str {
        match self {
            Self::Harness => "Choose harness",
            Self::Model | Self::CustomModel => "Choose model",
            Self::Effort => "Choose effort",
            Self::Permission => "Choose permission",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Harness => "Harnesses",
            Self::Model => "Models",
            Self::CustomModel => "Custom model ID",
            Self::Effort => "Effort",
            Self::Permission => "Permissions",
        }
    }

    const fn slug(self) -> &'static str {
        match self {
            Self::Harness => "harness",
            Self::Model => "model",
            Self::CustomModel => "custom-model",
            Self::Effort => "effort",
            Self::Permission => "permission",
        }
    }

    pub(super) fn width(self, available: f32) -> f32 {
        available.min(match self {
            Self::Harness => 220.,
            Self::Model | Self::CustomModel => 340.,
            Self::Effort => 180.,
            Self::Permission => 250.,
        })
    }

    pub(super) fn option_key(self, index: usize) -> String {
        format!("start-{}-{index}", self.slug())
    }
}

impl super::Model {
    pub(super) fn picker_kind(&self) -> Option<Kind> {
        self.picker.map(|picker| picker.kind)
    }

    pub(super) fn opened_from(&self) -> Option<Kind> {
        self.picker_kind().map(Kind::owner)
    }

    pub(super) fn toggle_picker(&mut self, kind: Kind, selected: usize, tx: &mut Tx) {
        if self.opened_from() == Some(kind) {
            self.close_picker(tx);
        } else {
            self.open_picker(kind, selected, tx);
        }
    }

    pub(super) fn open_picker(&mut self, kind: Kind, selected: usize, tx: &mut Tx) {
        self.picker = Some(Picker {
            kind,
            active: selected,
        });
        self.slide = Slide::default();
        if kind == Kind::Effort {
            tx.focus(EFFORT_TRACK, false);
        } else {
            tx.focus(kind.option_key(selected), false);
        }
    }

    pub(crate) fn close_picker(&mut self, tx: &mut Tx) -> bool {
        let Some(picker) = self.picker.take() else {
            return false;
        };
        self.forget_custom();
        tx.focus(picker.kind.trigger(), false);
        true
    }

    pub(super) fn settle(&mut self, tx: &mut Tx) {
        self.picker = None;
        self.forget_custom();
        tx.focus(DRAFT, false);
    }

    fn move_focus(&mut self, kind: Kind, index: usize) {
        if self.picker_kind() == Some(kind) {
            self.picker = Some(Picker {
                kind,
                active: index,
            });
        }
    }

    fn choose_harness(&mut self, harness: AgentPreset, tx: &mut Tx) {
        self.set_harness(harness);
        self.settle(tx);
    }

    pub(super) fn browse_harness(&mut self, harness: AgentPreset) {
        self.set_harness(harness);
        self.forget_custom();
        self.slide = Slide::default();
        self.picker = Some(Picker {
            kind: Kind::Model,
            active: 0,
        });
    }

    fn set_harness(&mut self, harness: AgentPreset) {
        if self.harness != harness {
            self.selection = super::defaults::Selection::Harness;
            self.harness = harness;
            self.effort = None;
            self.choice = None;
        } else if self.selection == super::defaults::Selection::Automatic {
            self.selection = super::defaults::Selection::Harness;
        }
    }

    pub(super) fn choose_default(&mut self, tx: &mut Tx) {
        self.selection = super::defaults::Selection::Explicit;
        self.choice = None;
        self.settle(tx);
    }

    pub(super) fn choose_model(&mut self, id: &str, tx: &mut Tx) {
        let Some(id) = ModelId::parse(id) else {
            return;
        };
        self.selection = super::defaults::Selection::Explicit;
        self.choice = Some(id);
        self.settle(tx);
    }

    fn choose_permission(&mut self, mode: PermissionMode, tx: &mut Tx) {
        self.permission_mode = mode;
        self.settle(tx);
    }
}

pub(super) fn trigger(
    kind: Kind,
    value: String,
    selected: usize,
    model: &super::Model,
    pending: bool,
) -> El {
    let open = model.opened_from() == Some(kind);
    let mut item = row()
        .key(kind.trigger())
        .label(kind.trigger())
        .help(value.clone())
        .a11y_value(value)
        .role("button")
        .has_popup(HasPopup::Listbox)
        .expanded(open)
        .h(32.)
        .px(8.)
        .gap(6.)
        .radius(6.)
        .center_y();
    if pending {
        return item;
    }
    item = item
        .focusable(true)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.home.start_chat.toggle_picker(kind, selected, tx);
        })
        .on_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            if !matches!(event.key, Key::Down | Key::Up) || event.mods != rune::Mods::default() {
                return false;
            }
            if s.home.start_chat.opened_from() != Some(kind) {
                s.home.start_chat.open_picker(kind, selected, tx);
            }
            true
        });
    if open {
        let fill = crate::ui::theme::overlay(0xffff_ff1a);
        item.fill(fill).hover_fill(fill)
    } else {
        item.hover_fill(crate::ui::theme::wash().alpha(0.06))
    }
}

pub(super) fn chevron() -> El {
    icon(
        Mark::new(Glyph::ChevronDown, "m2.5 4 2.5 2.5L7.5 4"),
        10.,
        DIM,
    )
}

pub(super) fn option(
    kind: Kind,
    index: usize,
    count: usize,
    name: String,
    selected: bool,
    active: bool,
) -> El {
    row()
        .key(kind.option_key(index))
        .label(name)
        .role("option")
        .checked(selected)
        .position_in_set(index + 1, count)
        .focusable(true)
        .focus_selected(active)
        .press_on_return()
        .h(ROW_HEIGHT)
        .px(10.)
        .gap(8.)
        .center_y()
        .radius(6.)
        .fill(if active {
            ink(SELECTION)
        } else {
            Color::TRANSPARENT
        })
        .group_fill(Color::TRANSPARENT)
        .hover_fill(ink(SELECTION))
}

pub(super) fn check(selected: bool) -> Option<El> {
    selected.then(|| label(CHECK, 14., FG).a11y_hidden())
}

pub(super) fn listbox(kind: Kind, count: usize, items: El) -> El {
    let visible = count.clamp(1, MAX_VISIBLE);
    let inner_height = ROW_HEIGHT * f32::from(u8::try_from(visible).unwrap_or(1));
    let mut content = col();
    if count > MAX_VISIBLE {
        content = content.max_h(inner_height).scroll(ScrollSpec::default());
    }
    content.child(
        items
            .hover_group_pointer()
            .role("listbox")
            .label(kind.title())
            .focus_group()
            .focus_group_wrap(true)
            .on_focus_group_move(move |s: &mut State, step: FocusGroupMove, _: &mut Tx| {
                s.home.start_chat.move_focus(kind, step.index);
            }),
    )
}

pub(super) fn card(width: f32) -> El {
    col()
        .w(width)
        .padding(PADDING)
        .radius(8.)
        .fill(ink(SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .hit()
        .transition(rune::Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, rune::Curve::linear(0.))
        .box_shadow(rune::Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..rune::Shadow::default()
        })
}

pub(super) fn anchored(popup: El, kind: Kind) -> El {
    popup
        .key("start-chat-picker")
        .anchored_fit(kind.trigger(), rune::Side::Top, rune::Align::Start, GAP)
        .anchored_in(crate::features::editor::CHAT_PANEL)
        .on_escape(|s: &mut State, tx: &mut Tx| {
            s.home.start_chat.close_picker(tx);
        })
}

pub(super) fn shell(kind: Kind, count: usize, items: El, available: f32) -> El {
    anchored(card(kind.width(available)), kind).child(listbox(kind, count, items))
}

fn harness_list(model: &super::Model, active: usize, width: f32) -> El {
    let kind = Kind::Harness;
    let mut items = col();
    let count = model.providers().count();
    for (i, harness) in model.providers().enumerate() {
        let selected = model.harness == harness;
        let name = model.provider_name(harness);
        let item = option(kind, i, count, name.to_owned(), selected, i == active)
            .child(label(name, 14., if selected { FG } else { SOFT }))
            .child(spacer())
            .children(check(selected))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.start_chat.choose_harness(harness, tx);
            });
        items = items.child(item);
    }
    shell(kind, count, items, width)
}

pub(super) fn effort_card(model: &super::Model, levels: &[Effort], width: f32) -> El {
    Slider {
        track: EFFORT_TRACK,
        stop: "start-effort",
        levels,
        effort: model.active_effort(levels),
        slide: model.slide,
        act: |s, change, _| {
            let start = &mut s.home.start_chat;
            if let Some(effort) = start.slide.apply(change) {
                start.effort = Some(effort);
            }
        },
    }
    .view(width)
}

fn effort_slider(model: &super::Model, levels: &[Effort], width: f32) -> El {
    effort_card(model, levels, width)
        .key("start-chat-picker")
        .anchored_fit(
            Kind::Effort.trigger(),
            rune::Side::Top,
            rune::Align::Start,
            GAP,
        )
        .on_escape(|s: &mut State, tx: &mut Tx| {
            s.home.start_chat.close_picker(tx);
        })
}

fn permission_list(model: &super::Model, active: usize, width: f32) -> El {
    let kind = Kind::Permission;
    let mut items = col();
    for (i, (mode, title, detail)) in PERMISSIONS.into_iter().enumerate() {
        let selected = model.permission_mode == mode;
        let item = option(
            kind,
            i,
            PERMISSIONS.len(),
            title.to_owned(),
            selected,
            i == active,
        )
        .description_static(detail)
        .child(label(title, 14., if selected { FG } else { SOFT }))
        .child(label(detail, 12., DIM))
        .child(spacer())
        .children(check(selected))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.home.start_chat.choose_permission(mode, tx);
        });
        items = items.child(item);
    }
    shell(kind, PERMISSIONS.len(), items, width)
}

pub(super) fn view(
    model: &super::Model,
    offers: &[krad_domain::ModelOffer],
    width: f32,
) -> Option<El> {
    let picker = model.picker?;
    Some(match picker.kind {
        Kind::Harness => harness_list(model, picker.active, width),
        Kind::Model => {
            let options = super::models::model_options(model.harness, offers);
            super::model_list::view(model, &options, picker.active, width)
        }
        Kind::CustomModel => return super::custom::view(model, GAP, width),
        Kind::Effort => {
            let levels = model.effort_levels(offers);
            if levels.is_empty() {
                return None;
            }
            effort_slider(model, &levels, width)
        }
        Kind::Permission => permission_list(model, picker.active, width),
    })
}
