use super::suggest;
use crate::{
    ui::{
        island,
        tokens::{button, icon, ink, keys, label, DIM, FG, RAISED, SOFT},
    },
    State,
};
use krad_domain::{
    AgentPreset, BetaSettings, Effort, HomeDesign, ModelId, ModelOffer, PermissionMode,
    DEFAULT_CHAT_HARNESS,
};
use rune::{col, row, spacer, text_input, El, Key, Mods, ScrollSpec, TextEdit, TextStyle, Tx};

mod attachments;
mod custom;
pub(super) mod deck;
mod defaults;
mod handoff;
mod immersive;
pub(crate) use defaults::Defaults;
pub(crate) use handoff::{fork_from, restored_turns, split_history, Fork};
mod model_list;
mod models;
mod picker;
mod toolbar;
use toolbar::controls;

use crate::runtime::model_id::CustomProblem;
use models::ModelOption;
use picker::{Kind, Picker};

pub(super) const DRAFT: &str = "new-chat-draft";
const COMPOSER_WIDTH: f32 = 720.;
const COMPOSER_HEIGHT: f32 = 114.;
const INPUT_HEIGHT: f32 = 64.;
const INPUT_TOP: f32 = 16.;
const SIDE_PADDING: f32 = 16.;
const PALETTE_NAME_WIDTH_MAC: f32 = 480.;
const PALETTE_NAME_WIDTH: f32 = 560.;
const ERROR: u32 = 0xf1_7471;
const PLACEHOLDER: &str = "Ask anything, / for commands, @ for context...";
const LEAD_PROMPT: &str =
    "Coordinate a team of workers to plan, implement and verify this task in parallel.";
const REVIEW_PROMPT: &str =
    "Review the local changes and identify bugs, regressions and missing tests. Do not edit files.";
const KRADDIE_CHIP: &str = "Chat with a Kraddie";
const HARNESSES: [AgentPreset; 4] = [
    AgentPreset::ClaudeCode,
    AgentPreset::Codex,
    AgentPreset::Opencode,
    AgentPreset::Gateway,
];
const PERMISSIONS: [(PermissionMode, &str, &str); 3] = [
    (
        PermissionMode::AcceptEdits,
        "Accept edits",
        "Auto-approve edits",
    ),
    (PermissionMode::Manual, "Manual", "Ask before tools"),
    (PermissionMode::Auto, "Auto", "Run without asking"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    Palette,
    Variants,
    Kraddies,
}

pub(crate) struct Model {
    pub(crate) voice: crate::shell::voice::Dictation,
    pub(crate) harness: AgentPreset,
    pub(crate) choice: Option<ModelId>,
    pub(crate) permission_mode: PermissionMode,
    effort: Option<Effort>,
    slide: super::effort::slider::Slide,
    remembered_effort: Option<Effort>,
    pub(crate) draft: TextEdit,
    pub(super) suggest: super::suggest::Suggest,
    handoff: Option<handoff::Handoff>,
    images: attachments::Images,
    pub(crate) intent: Option<Intent>,
    primary: [AgentPreset; HARNESSES.len()],
    agents: std::sync::Arc<[(AgentPreset, String)]>,
    selection: defaults::Selection,
    applied: Option<defaults::Applied>,
    picker: Option<Picker>,
    custom: TextEdit,
    custom_problem: Option<CustomProblem>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            harness: DEFAULT_CHAT_HARNESS,
            choice: None,
            permission_mode: PermissionMode::Manual,
            effort: None,
            slide: super::effort::slider::Slide::default(),
            remembered_effort: None,
            draft: TextEdit::new(""),
            voice: crate::shell::voice::Dictation::default(),
            suggest: super::suggest::Suggest::default(),
            handoff: None,
            images: attachments::Images::default(),
            intent: None,
            primary: HARNESSES,
            agents: std::sync::Arc::default(),
            applied: None,
            selection: defaults::Selection::Automatic,
            picker: None,
            custom: TextEdit::new(""),
            custom_problem: None,
        }
    }
}

impl Model {
    pub(crate) fn dismiss_picker(&mut self) -> bool {
        self.forget_custom();
        self.picker.take().is_some()
    }

    pub(crate) fn poll_suggest(
        &mut self,
        offers: &super::suggest::Offers<'_>,
        bridge: &crate::runtime::bridge::Bridge,
        tx: &mut Tx,
    ) -> bool {
        self.suggest.sync(&self.draft, offers, bridge, tx)
    }

    pub(crate) fn skill_message(
        &self,
        settings: &krad_domain::SkillSettings,
        text: String,
    ) -> String {
        self.suggest.message(Some(self.harness), settings, text)
    }

    pub(crate) fn take_intent(&mut self) -> Option<Intent> {
        self.intent.take()
    }

    pub(crate) fn has_input(&self) -> bool {
        !self.draft.text.trim().is_empty()
    }

    pub(crate) fn can_start(&self, pending: bool) -> bool {
        !pending
            && !self.voice.busy()
            && self.can_hand_off()
            && self.has_input()
            && krad_runtime::runs_in_runtime(self.harness)
    }
}

fn is_template_prompt(text: &str) -> bool {
    text == LEAD_PROMPT || text == REVIEW_PROMPT
}

fn message_field(m: &Model, pending: bool, connected: bool) -> El {
    let input = super::pictures::field(text_input(&m.draft, TextStyle::new(14., 400.).lh(20.)))
        .key(DRAFT)
        .label("New chat message")
        .read_only(pending)
        .on_edit(|s: &mut State| &mut s.home.start_chat.draft)
        .on_input_key(move |s: &mut State, event, tx| {
            if s.home.start_chat.picker.is_none()
                && suggest::key(s, suggest::Surface::NewChat, event, tx)
            {
                return true;
            }
            if event.key == Key::Escape && s.home.start_chat.dismiss_picker() {
                return true;
            }
            if event.key != Key::Enter || event.mods != Mods::default() {
                return false;
            }
            if connected
                && s.home.start_chat.can_start(pending)
                && s.home.start_chat.picker.is_none()
            {
                s.home.create_chat();
            }
            true
        })
        .placeholder(PLACEHOLDER, ink(DIM))
        .color(ink(FG))
        .px(16.);
    crate::ui::field::growing(
        attachments::input(input, connected && !pending && !m.switching()),
        INPUT_HEIGHT,
        INPUT_TOP,
    )
}

fn composer(m: &Model, offers: &[ModelOffer], pending: bool, connected: bool, width: f32) -> El {
    let mut face = col()
        .key("new-chat-composer")
        .padding(1.)
        .fill(ink(RAISED))
        .border(
            1.,
            crate::ui::theme::wash().alpha(if m.images.hovered { 0.5 } else { 0.1 }),
        )
        .radius(10.);
    if m.has_images() {
        face = face.child(attachments::tray(m, pending));
    }
    attachments::drop_target(
        face.child(message_field(m, pending, connected))
            .child(controls(m, offers, pending, connected, width)),
        connected && !pending && !m.switching(),
    )
}

fn use_template(s: &mut State, prompt: &'static str, tx: &mut Tx) {
    let start = &mut s.home.start_chat;
    if start.draft.text.is_empty() || is_template_prompt(&start.draft.text) {
        start.draft.replace_text_recorded(prompt);
    }
    start.dismiss_picker();
    tx.focus(DRAFT, false);
}

fn ask_variants(s: &mut State) {
    s.home.start_chat.dismiss_picker();
    s.home.start_chat.intent = Some(Intent::Variants);
}

fn template_chip(title: &'static str) -> El {
    button(title)
        .h(28.)
        .px(10.)
        .border(1., crate::ui::theme::wash().alpha(0.08))
        .child(label(title, 13., SOFT))
}

const fn palette_keys(platform: rune::KeyPlatform) -> &'static str {
    match platform {
        rune::KeyPlatform::Mac => "⌘K",
        _ => "Ctrl+Shift+P",
    }
}

fn templates(width: f32, platform: rune::KeyPlatform) -> El {
    let palette_name_width = match platform {
        rune::KeyPlatform::Mac => PALETTE_NAME_WIDTH_MAC,
        _ => PALETTE_NAME_WIDTH,
    };
    let first = row()
        .gap(6.)
        .center_y()
        .children((width >= 480.).then(|| label("Templates", 13., DIM).mr(4.)))
        .child(
            template_chip("Lead with workers")
                .on_press(|s: &mut State, tx: &mut Tx| use_template(s, LEAD_PROMPT, tx)),
        )
        .child(template_chip("Variant run").on_press(ask_variants));
    let second = row()
        .gap(6.)
        .center_y()
        .child(
            template_chip("Review my diff")
                .on_press(|s: &mut State, tx: &mut Tx| use_template(s, REVIEW_PROMPT, tx)),
        )
        .children(crate::COMPANIONS_ENABLED.then(|| {
            template_chip(KRADDIE_CHIP).on_press(|s: &mut State| {
                s.home.start_chat.dismiss_picker();
                s.home.kraddies.open_selected_chat();
                s.home.start_chat.intent = Some(Intent::Kraddies);
            })
        }));
    let palette = button("Command palette")
        .h(28.)
        .px(10.)
        .gap(8.)
        .children((width >= palette_name_width).then(|| label("Command palette", 13., SOFT)))
        .child(keys(palette_keys(platform), 12., DIM))
        .on_press(|s: &mut State| {
            s.home.start_chat.dismiss_picker();
            s.home.start_chat.intent = Some(Intent::Palette);
        });
    if width < 706. {
        let first = first.child(spacer()).child(palette);
        return col().gap(6.).child(first).child(second);
    }
    row()
        .gap(6.)
        .center_y()
        .child(first)
        .child(second)
        .child(spacer())
        .child(palette)
}

#[cfg(test)]
pub(crate) fn view(model: &Model, project: &str, pending: bool, problem: Option<&str>) -> El {
    view_with_models(model, project, &[], pending, problem)
}

#[cfg(test)]
fn view_with_models(
    model: &Model,
    project: &str,
    models: &[ModelOffer],
    pending: bool,
    problem: Option<&str>,
) -> El {
    home_view(
        model,
        project,
        (models, None),
        pending,
        problem,
        &Stage {
            games: Some(&crate::shell::Arcade::default()),
            available: 800.,
            height: 720.,
            beta: BetaSettings::default(),
        },
        true,
    )
}

pub(crate) struct Stage<'a> {
    pub(crate) games: Option<&'a crate::shell::Arcade>,
    pub(crate) available: f32,
    pub(crate) height: f32,
    pub(crate) beta: BetaSettings,
}

fn notices(mut content: El, model: &Model, hint: Option<&str>, problem: Option<&str>) -> El {
    if let Some(hint) = hint.filter(|_| model.opened_from() == Some(Kind::Model)) {
        content = content.child(label(hint, 13., SOFT).wrap().key("new-chat-listing"));
    }
    if let Some(message) = &model.images.problem {
        content = content.child(label(message, 13., ERROR).wrap().key("new-image-problem"));
    }
    if let Some(message) = problem.or_else(|| model.voice.problem()) {
        content = content.child(
            label(message, 13., ERROR)
                .wrap()
                .selectable(true)
                .key("new-chat-status"),
        );
    }
    content
}

fn overlays(content: El, model: &Model, popup: Option<El>, width: f32) -> El {
    let content = content.children(popup.map(|popup| {
        popup.modal_tx(true, |s: &mut State, tx: &mut Tx| {
            s.home.start_chat.close_picker(tx);
        })
    }));
    if model.picker.is_some() {
        return content;
    }
    content.children(suggest::menu(
        &model.suggest,
        suggest::Surface::NewChat,
        width,
    ))
}

fn starting() -> El {
    row()
        .key("new-chat-starting")
        .h(24.)
        .center_y()
        .child(label("Starting…", 13., DIM))
}

pub(crate) fn home_view(
    model: &Model,
    project: &str,
    (models, listing_hint): (&[ModelOffer], Option<&str>),
    pending: bool,
    problem: Option<&str>,
    stage: &Stage<'_>,
    connected: bool,
) -> El {
    if stage.beta.home == HomeDesign::Immersive {
        return immersive::Home {
            model,
            project,
            offers: models,
            hint: listing_hint,
            pending,
            problem,
            connected,
        }
        .view(stage);
    }
    let width = (stage.available - 2. * SIDE_PADDING).min(COMPOSER_WIDTH);
    let mut content = col()
        .key("new-chat-content")
        .w_full()
        .max_w(COMPOSER_WIDTH)
        .gap(12.)
        .child(composer(model, models, pending, connected, width));
    if !pending {
        content = content
            .child(templates(width, rune::KeyPlatform::current()).key("new-chat-templates"))
            .child(
                row()
                    .key("new-chat-project")
                    .center_y()
                    .child(label(project, 13., SOFT).shrink().truncate_fade())
                    .child(spacer())
                    .child(
                        button("Cancel")
                            .h(28.)
                            .px(10.)
                            .child(label("Cancel", 13., SOFT))
                            .on_press(|s: &mut State| s.home.back_to_sessions()),
                    ),
            );
    }
    if pending {
        content = content.child(starting());
    }
    content = notices(content, model, listing_hint, problem);
    if !pending {
        content = overlays(content, model, picker::view(model, models, width), width);
    }
    let room = (stage.height - model.composer_height()) / 2.;
    let panel = island::surface(col())
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .clip_rounded(island::PANEL_RADIUS)
        .scroll(ScrollSpec::default())
        .items_center()
        .px(SIDE_PADDING)
        .pb(24.);
    if let Some(arcade) = stage.games {
        panel
            .child(arcade.banner(width, room).key("new-chat-arcade"))
            .child(content)
    } else {
        panel
            .child(spacer().key("new-chat-top"))
            .child(content)
            .child(spacer().key("new-chat-bottom"))
    }
}

#[cfg(test)]
mod tests;
