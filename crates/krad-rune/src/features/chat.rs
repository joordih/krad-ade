pub(crate) mod effort;
pub(crate) mod start;
pub(crate) mod suggest;
pub(crate) mod viewer;
use crate::{
    ui::tokens::{ink, label, mono, DIM, FG, RAISED, SOFT},
    State,
};
use krad_domain::{
    AcpPermissionKind, AskAnswer, AskKind, ChatImage, ChatMessage, Effort, LineChange, ModelId,
    PermissionMode, SessionId,
};
use krad_protocol::{AgentRef, ChatAsk, ChatCommand};
use rune::{col, el, row, spacer, El, LoopSpec, ScrollSpec, TextEdit, TextStyle, Tx};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

pub(crate) const PAGE_SIZE: usize = 48;
const COMPOSER_WIDTH: f32 = 644.;
const DRAFT_ONLY_HEIGHT: f32 = 62.;
const DRAFT_ONLY_TOP: f32 = 8.;
const PLAN_HEIGHT: f32 = 368.;
const SPIN: f64 = 0.8;
const COPY_FEEDBACK: Duration = Duration::from_secs(2);
const LIGHT: u32 = 0xed_e8e4;
const DARK: u32 = 0x12_1212;
const SURFACE: u32 = 0x1c_1c1c;
const DISABLED: u32 = 0x3a_3a3a;
const GREEN: u32 = 0x6b_d586;
const ERROR: u32 = 0xf1_7471;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkerKind {
    Running,
    Waiting,
    Done,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkerTarget {
    pub(crate) session: SessionId,
    pub(crate) chat: AgentRef,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkerInfo {
    pub(crate) target: WorkerTarget,
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) harness: String,
    pub(crate) kind: WorkerKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModelChoice {
    pub(crate) provider: String,
    pub(crate) name: String,
    pub(crate) id: ModelId,
    pub(crate) context: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ComposerAction {
    SetModel(ModelId),
    SetEffort(Effort),
    SetPermissionMode(PermissionMode),
    SetAgentMode(krad_domain::AcpModeId),
    AttachmentError(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Earlier {
    #[default]
    None,
    Available,
    Local,
    Loading,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SubagentAsk<'a> {
    pub(crate) request: &'a ChatAsk,
    pub(crate) count: usize,
    pub(crate) name: &'a str,
    pub(crate) problem: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Meta<'a> {
    pub(crate) reduced: bool,
    pub(crate) panel_width: Option<f32>,
    pub(crate) harness: Option<krad_domain::AgentPreset>,
    pub(crate) agents: &'a [(krad_domain::AgentPreset, String)],
    pub(crate) model_id: Option<&'a ModelId>,
    pub(crate) model_label: &'a str,
    pub(crate) models: &'a [ModelChoice],
    pub(crate) listing_hint: Option<&'a str>,
    pub(crate) effort: Option<Effort>,
    pub(crate) efforts: &'a [Effort],
    pub(crate) permission_mode: Option<PermissionMode>,
    pub(crate) agent_modes: Option<&'a krad_domain::AcpModes>,
    pub(crate) workers: &'a [WorkerInfo],
    pub(crate) queued: &'a [krad_domain::Prompt],
    pub(crate) status: Option<&'a str>,
    pub(crate) subagent_ask: Option<SubagentAsk<'a>>,
    pub(crate) can_attach: bool,
    pub(crate) images: &'a [ChatImage],
    pub(crate) attaching: usize,
    pub(crate) earlier: Earlier,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Picker {
    Agent,
    Model,
    Effort,
    Mode(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReplyId {
    Live(usize),
    Restored(usize),
    Block(u64),
}

const SHIELD: crate::ui::glyphs::Mark = crate::ui::glyphs::Mark::new(
    crate::ui::glyphs::Glyph::Shield,
    "M8 2L13 4V8C13 11 11 13 8 14C5 13 3 11 3 8V4Z",
);

pub(crate) struct Model {
    pub(crate) seat: Seat,
    pub(crate) folder: Option<std::path::PathBuf>,
    pub(crate) voice: crate::shell::voice::Dictation,
    selection: Option<std::rc::Rc<str>>,
    response: permission::Response,
    draft: TextEdit,
    pub(crate) editing: Option<editing::Editing>,
    suggest: suggest::Suggest,
    pending: bool,
    expanded: HashSet<(usize, usize)>,
    closing: HashSet<(usize, usize)>,
    expanded_outputs: HashSet<(usize, usize)>,
    copied: Option<(ReplyId, Instant)>,
    picker: Option<Picker>,
    effort: effort::slider::Slide,
    custom_id: TextEdit,
    pub(crate) pending_action: Option<ComposerAction>,
    pub(crate) context: crate::features::session::context::History,
    stream: stream::Stream,
    visible: usize,
    reading: Reading,
    wants_earlier: bool,
    offers: Vec<Offer>,
    attachment_owner: std::sync::Arc<()>,
    drop_over: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            seat: Seat::default(),
            selection: None,
            folder: None,
            response: permission::Response::default(),
            draft: TextEdit::new(""),
            editing: None,
            suggest: suggest::Suggest::default(),
            voice: crate::shell::voice::Dictation::default(),
            pending: false,
            expanded: HashSet::new(),
            closing: HashSet::new(),
            expanded_outputs: HashSet::new(),
            copied: None,
            picker: None,
            effort: effort::slider::Slide::default(),
            custom_id: TextEdit::new(""),
            pending_action: None,
            context: crate::features::session::context::History::default(),
            stream: stream::Stream::default(),
            visible: PAGE_SIZE,
            reading: Reading::default(),
            wants_earlier: false,
            offers: Vec::new(),
            attachment_owner: std::sync::Arc::default(),
            drop_over: false,
        }
    }
}

impl Model {
    pub(crate) fn at(seat: Seat) -> Self {
        Self {
            seat,
            ..Self::default()
        }
    }

    pub(crate) fn reset_timeline(&mut self) {
        self.selection = None;
        self.attachment_owner = std::sync::Arc::default();
        self.drop_over = false;
        self.stream = stream::Stream::default();
        self.reading.page = conversation::Page::Latest;
        self.reading.restoring = self.reading.position.is_some();
        if !self.reading.restoring {
            self.visible = PAGE_SIZE;
        }

        self.expanded.clear();
        self.closing.clear();
        self.expanded_outputs.clear();
        self.copied = None;
        self.wants_earlier = false;
    }

    pub(crate) fn poll_voice(&mut self, tx: &mut Tx) -> bool {
        self.voice.poll(&mut self.draft, tx)
    }
    pub(crate) fn poll_suggest(
        &mut self,
        offers: &suggest::Offers<'_>,
        bridge: &crate::runtime::bridge::Bridge,
        tx: &mut Tx,
    ) -> bool {
        self.suggest.sync(&self.draft, offers, bridge, tx)
    }
    pub(crate) fn skill_message(
        &self,
        harness: Option<krad_domain::AgentPreset>,
        settings: &krad_domain::SkillSettings,
        text: String,
    ) -> String {
        self.suggest.message(harness, settings, text)
    }
    #[cfg(debug_assertions)]
    pub(crate) fn snapshot_modes(&mut self) {
        self.picker = Some(Picker::Mode(0));
    }
    pub(crate) fn draft_mut(&mut self) -> &mut TextEdit {
        &mut self.draft
    }
    pub(crate) fn draft_text(&self) -> &str {
        &self.draft.text
    }
    pub(crate) fn outgoing_text(&self) -> String {
        pictures::outgoing(&self.draft)
    }
    pub(crate) fn pictures(&self) -> Vec<String> {
        pictures::ids(&self.draft)
    }
    pub(crate) fn place_picture(&mut self, number: Option<usize>, id: &str, name: &str) {
        if !number.is_some_and(|number| pictures::fill(&mut self.draft, number, id)) {
            pictures::insert(&mut self.draft, id, name);
        }
    }
    pub(crate) fn restore_picture(&mut self, number: usize, id: &str) {
        pictures::fill(&mut self.draft, number, id);
    }
    pub(crate) fn drop_picture(&mut self, number: usize) {
        pictures::drop_number(&mut self.draft, number);
    }
    pub(crate) fn restore_draft(&mut self, text: String) {
        self.draft.replace_text(text);
    }

    pub(crate) fn add_to_draft(&mut self, text: &str, tx: &mut Tx) {
        if self.sending() {
            return;
        }
        let kept = &self.draft.text;
        let separator = if kept.is_empty() || kept.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        pictures::append(&mut self.draft, &format!("{separator}{text}"));
        tx.focus(self.seat.key(composer::DRAFT), false);
    }

    pub(crate) fn take_action(&mut self) -> Option<ComposerAction> {
        self.pending_action.take()
    }

    pub(crate) fn leave_saved_page(&mut self) {
        if matches!(self.reading.page, conversation::Page::Saved { .. }) {
            self.reading = Reading::default();
        }
    }

    pub(crate) fn leave_live_page(&mut self) {
        self.reading.page = conversation::Page::Latest;
        self.visible = self.visible.min(2 * PAGE_SIZE);
    }

    pub(crate) fn window(&self) -> usize {
        self.visible
    }

    pub(crate) fn take_earlier(&mut self) -> bool {
        std::mem::take(&mut self.wants_earlier)
    }

    fn show_earlier(&mut self, earlier: Earlier) {
        self.visible = self.visible.saturating_add(PAGE_SIZE);
        if earlier == Earlier::Available {
            self.wants_earlier = true;
        }
    }

    pub(crate) fn is_picking_model(&self) -> bool {
        matches!(self.picker, Some(Picker::Agent | Picker::Model))
    }

    pub(crate) fn toggle_agents(&mut self) {
        let is_open = matches!(self.picker, Some(Picker::Agent));
        self.close_popovers();
        self.picker = (!is_open).then_some(Picker::Agent);
    }

    pub(crate) fn close_popovers(&mut self) -> bool {
        let was_open = self.picker.take().is_some();
        self.effort = effort::slider::Slide::default();
        self.custom_id.replace_text("");
        was_open
    }

    fn can_send(&self, busy: bool) -> bool {
        !busy && !self.pending && !self.draft.text.trim().is_empty()
    }

    pub(crate) fn start_submission(&mut self, text: String) {
        self.restore_draft(text);
        self.pending = true;
    }

    pub(crate) fn submission_finished(&mut self, accepted: bool) {
        if std::mem::take(&mut self.pending) && accepted {
            self.draft.replace_text("");
            if !matches!(self.reading.page, conversation::Page::Latest) {
                self.reading = Reading::default();
            }
        }
    }

    fn toggle(&mut self, key: (usize, usize)) {
        if self.expanded.remove(&key) {
            self.closing.insert(key);
        } else {
            self.closing.remove(&key);
            self.expanded.insert(key);
        }
    }

    pub(crate) fn is_output_expanded(&self, key: (usize, usize)) -> bool {
        self.expanded_outputs.contains(&key)
    }

    pub(crate) fn toggle_output(&mut self, key: (usize, usize)) {
        if !self.expanded_outputs.remove(&key) {
            self.expanded_outputs.insert(key);
        }
    }

    pub(crate) fn expire_copy(&mut self, now: Instant) -> bool {
        self.copied
            .take_if(|(_, when)| now.duration_since(*when) >= COPY_FEEDBACK)
            .is_some()
    }

    fn is_copied(&self, index: ReplyId) -> bool {
        self.copied
            .is_some_and(|(at_index, when)| at_index == index && when.elapsed() < COPY_FEEDBACK)
    }
}

fn count_f32(value: usize) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

pub(crate) fn ring(size: f32, running: bool) -> El {
    let base = el()
        .size(size, size)
        .radius(size / 2.)
        .border(1.5, ink(DISABLED));
    if running {
        base.child(
            el().size(size / 2., 1.5)
                .absolute(size / 4., 0.)
                .fill(ink(SOFT)),
        )
        .looping(LoopSpec::rotation(SPIN))
    } else {
        base
    }
}

mod composer;
mod conversation;
mod seat;
pub(crate) use seat::Seat;
pub(crate) mod editing;
pub(crate) mod pictures;
mod selection;
pub(crate) use selection::{append_quote, selection_menu};
mod permission;
mod stream;
pub(crate) use composer::dock;
pub(crate) use composer::{
    format_label, pasted, pick_images, Offer, ATTACH_HELP, ATTACH_LABEL, IMAGE_EXTENSIONS,
};
pub(crate) use conversation::timeline;

pub(crate) fn draft_only(model: &Model) -> El {
    col()
        .key("session-draft-only")
        .w_full()
        .max_w(COMPOSER_WIDTH)
        .padding(10.)
        .gap(6.)
        .child(
            crate::ui::field::growing(
                pictures::field(rune::text_input(
                    &model.draft,
                    TextStyle::new(14., 400.).lh(20.),
                ))
                .key(composer::DRAFT)
                .label("Message draft")
                .read_only(model.pending)
                .px(12.)
                .color(ink(FG))
                .placeholder("Draft a message…", ink(DIM))
                .on_edit(|s: &mut State| &mut s.home.chat.draft),
                DRAFT_ONLY_HEIGHT,
                DRAFT_ONLY_TOP,
            )
            .radius(8.)
            .fill(ink(RAISED)),
        )
        .child(label(
            "Draft only · Sending requires a live connection",
            12.,
            SOFT,
        ))
}

#[derive(Default)]
struct Reading {
    page: conversation::Page,
    position: Option<(String, f32)>,
    restoring: bool,
}

#[derive(Clone)]
pub(crate) enum Messages {
    Live(std::sync::Arc<crate::runtime::chat::feed::SharedChat>),
    Saved(std::sync::Arc<[std::sync::Arc<ChatMessage>]>, usize),
}

impl Messages {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Live(chat) => chat.tail.messages.len(),
            Self::Saved(messages, _) => messages.len(),
        }
    }

    pub(crate) fn at(&self, index: usize) -> &ChatMessage {
        match self {
            Self::Live(chat) => &chat.tail.messages[index],
            Self::Saved(messages, _) => &messages[index],
        }
    }

    pub(crate) fn is_written_at(&self, index: usize) -> bool {
        index + 1 == self.len() && self.at(index).running
    }

    fn from(&self) -> usize {
        match self {
            Self::Live(chat) => chat.tail.from,
            Self::Saved(_, first) => *first,
        }
    }
}

pub(crate) fn saved_timeline(
    model: &Model,
    messages: &std::sync::Arc<[std::sync::Arc<ChatMessage>]>,
    earlier: Earlier,
) -> El {
    timeline(
        model,
        Messages::Saved(std::sync::Arc::clone(messages), usize::MAX - messages.len()),
        false,
        earlier,
        true,
    )
}
pub(crate) use composer::DRAFT;
#[cfg(test)]
use conversation::tool_group_summary;
pub(crate) use conversation::{adjacent_message, assistant_text, Place};
use permission::permission;
pub(crate) use permission::{
    agent_options, ask_details, open_link, permission_commands, valid_answer, Weight,
};

#[cfg(test)]
pub(crate) fn view(
    m: &Model,
    messages: &[ChatMessage],
    busy: bool,
    problem: Option<&str>,
    asks: &[ChatAsk],
) -> El {
    view_with_meta(m, messages, busy, problem, asks, &Meta::default())
}

#[cfg(test)]
pub(crate) fn view_with_meta(
    m: &Model,
    messages: &[ChatMessage],
    busy: bool,
    problem: Option<&str>,
    asks: &[ChatAsk],
    meta: &Meta<'_>,
) -> El {
    live_view(
        m,
        Messages::Saved(
            messages.iter().cloned().map(std::sync::Arc::new).collect(),
            0,
        ),
        busy,
        problem,
        asks,
        meta,
    )
}

pub(crate) fn live_view(
    m: &Model,
    messages: Messages,
    busy: bool,
    problem: Option<&str>,
    asks: &[ChatAsk],
    meta: &Meta<'_>,
) -> El {
    let conversation = match meta.status {
        Some(status) => col()
            .grow(1.)
            .min_h(0.)
            .center()
            .px(12.)
            .child(label(status, 13., DIM).wrap()),
        None => timeline(m, messages, busy, meta.earlier, meta.reduced),
    };
    let mut body = col()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .items_center()
        .px(12.)
        .pb(12.)
        .gap(8.)
        .child(conversation);
    if let Some(problem) = problem.or_else(|| m.voice.problem()) {
        body = body.child(
            label(problem, 13., ERROR)
                .max_w(COMPOSER_WIDTH)
                .wrap()
                .selectable(true),
        );
    }
    if let Some(hint) = meta.listing_hint.filter(|_| m.is_picking_model()) {
        body = body.child(label(hint, 13., SOFT).max_w(COMPOSER_WIDTH).truncate_fade());
    }
    body.child(dock(m, busy, asks, meta))
}

#[cfg(test)]
mod tests;
