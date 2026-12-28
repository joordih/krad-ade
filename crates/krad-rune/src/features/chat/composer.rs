use super::{
    permission, ring, suggest, ComposerAction, Meta, Model, Picker, Seat, SubagentAsk, WorkerInfo,
    WorkerKind, COMPOSER_HEIGHT, COMPOSER_WIDTH, DARK, DISABLED, ERROR, GREEN, LIGHT, PLAN_HEIGHT,
    SURFACE,
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{icon, ink, label, DIM, FG, RAISED, SOFT},
    State,
};
use krad_domain::{AskKind, Effort};
use krad_protocol::ChatAsk;
use rune::{
    col, el, row, spacer, text_input, Color, El, Key, KeyEvent, Mods, ScrollSpec, TextStyle, Tx,
};

const QUESTIONS_HEIGHT: f32 = 372.;
const WORKER_ROW_HEIGHT: f32 = 26.;
const ROW_GAP: f32 = 6.;
const ROOMY: f32 = 480.;
const TIGHT_GAP: f32 = 4.;
const TOOLBAR_PADDING: f32 = 10.;
const TIGHT_PADDING: f32 = 8.;
const FACE_RADIUS: f32 = 12.;
const PILL_FILL: f32 = 0.06;
const PILL_HOVER: f32 = 0.1;
const CONTROL_HEIGHT: f32 = 32.;
const INPUT_HEIGHT: f32 = 56.;
const AMBER: u32 = 0xf2_cf76;
const CONTROL_INK: u32 = 0xdb_dbdb;
const WORKER_CHECK: Mark = Mark::new(Glyph::Check, "m1.5 5.5 2.2 2.2L8.5 2.5");
const TIGHT_CONTROL: f32 = 24.;
const EFFORT_MARK: f32 = 13.;
const EFFORT_UNLIT: u32 = 0x6a_6a6a;
const EFFORT_UNSET: &str = "Effort";
const EFFORT_BARS: [f32; 4] = [4., 7., 10., 13.];
const CARET_DOWN: Mark = Mark::new(Glyph::ChevronDown, "m2.5 4 2.5 2.5L7.5 4");
const PLUS: Mark = Mark::new(Glyph::Add, "M8 3v10M3 8h10");
const SEND_ARROW: Mark = Mark::new(Glyph::ArrowUp, "M7 11.5v-9M3 6.5l4-4 4 4");
const QUEUED: &str = "After this turn";
const QUEUED_ROW_HEIGHT: f32 = 26.;
const QUEUED_VISIBLE: f32 = 4.;
const SUBAGENT_PLACEHOLDER: &str = "Message this subagent…";
const PLACEHOLDER: &str = "Ask anything, / for commands, @ for context...";
pub(crate) const DRAFT: &str = "chat-draft";
#[derive(Clone, Copy, Debug)]
struct Readiness {
    busy: bool,
    images: bool,
    attaching: bool,
}

impl Readiness {
    fn new(m: &Model, busy: bool, meta: &Meta<'_>) -> Self {
        Self {
            busy: busy && m.seat == Seat::Main,
            images: !meta.images.is_empty(),
            attaching: meta.attaching > 0,
        }
    }
}

impl Model {
    fn can_submit(&self, ready: Readiness) -> bool {
        !self.voice.busy()
            && !ready.attaching
            && (self.can_send(ready.busy) || (ready.images && !ready.busy && !self.pending))
    }
}

fn submit(seat: Seat, s: &mut State, ready: Readiness, tx: &mut Tx) {
    seat.chat_mut(s).close_popovers();
    if !seat.chat(s).can_submit(ready) {
        return;
    }
    let text = seat.chat(s).outgoing_text();
    let is_sent = match seat {
        Seat::Main => s.home.submit(text),
        Seat::Subagent => s.home.send_to_subagent(text),
    };
    if is_sent {
        let chat = seat.chat_mut(s);
        chat.attachment_owner = std::sync::Arc::default();
        match seat {
            Seat::Main => chat.pending = true,
            Seat::Subagent => chat.draft.replace_text(""),
        }
    }
    tx.focus(seat.key(DRAFT), false);
}

fn keyboard(seat: Seat, s: &mut State, event: &KeyEvent, ready: Readiness, tx: &mut Tx) -> bool {
    if seat.chat(s).picker.is_none() && suggest::key(s, suggest::Surface::Chat(seat), event, tx) {
        return true;
    }
    if event.key == Key::Escape {
        return seat.chat_mut(s).close_popovers();
    }
    if event.key != Key::Enter || event.mods != Mods::default() {
        return false;
    }
    submit(seat, s, ready, tx);
    true
}

fn control(key: impl Into<String>) -> El {
    row()
        .key(key.into())
        .h(CONTROL_HEIGHT)
        .px(8.)
        .gap(6.)
        .radius(6.)
        .center_y()
}

pub(super) fn pill(item: El) -> El {
    item.fill(crate::ui::theme::wash().alpha(PILL_FILL))
}

fn toolbar_button(key: impl Into<String>, title: &'static str, active: bool) -> El {
    let item = control(key)
        .label(title)
        .role("button")
        .focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(PILL_HOVER));
    if active {
        item.fill(crate::ui::theme::wash().alpha(PILL_HOVER))
    } else {
        pill(item)
    }
}

fn stop_button(seat: Seat) -> El {
    row()
        .key(seat.key("chat-stop"))
        .label("Stop")
        .role("button")
        .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
        .radius(8.)
        .center()
        .fill(ink(LIGHT))
        .focusable(true)
        .child(el().size(10., 10.).radius(2.).fill(ink(DARK)))
        .on_press(move |s: &mut State| match seat {
            Seat::Main => s.home.interrupt(),
            Seat::Subagent => s.home.stop_subagent(),
        })
}

fn send_controls(m: &Model, busy: bool, ready: Readiness) -> El {
    let can_queue = m.seat == Seat::Subagent && m.can_submit(ready);
    row()
        .gap(ROW_GAP)
        .children(busy.then(|| stop_button(m.seat)))
        .children((!busy || can_queue).then(|| send_button(m, ready)))
}

fn send_button(m: &Model, ready: Readiness) -> El {
    let seat = m.seat;
    let enabled = m.can_submit(ready);
    let mut button = row()
        .key(seat.key("chat-send"))
        .label("Send")
        .role("button")
        .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
        .radius(8.)
        .center()
        .fill(ink(if enabled { LIGHT } else { DISABLED }))
        .child(icon(SEND_ARROW, 14., if enabled { DARK } else { DIM }));
    if enabled {
        button = button
            .focusable(true)
            .on_press(move |s: &mut State, tx: &mut Tx| submit(seat, s, ready, tx));
    }
    button
}

fn selected_model(meta: &Meta<'_>) -> Option<usize> {
    let by_id = |id: &str| {
        meta.models
            .iter()
            .position(|choice| choice.id.as_str() == id)
    };
    if let Some(index) = meta.model_id.and_then(|id| by_id(id.as_str())) {
        return Some(index);
    }
    if meta.model_label.is_empty() {
        return None;
    }
    by_id(meta.model_label).or_else(|| {
        meta.models
            .iter()
            .position(|choice| choice.name == meta.model_label)
    })
}

fn model_name<'a>(meta: &Meta<'a>, selected: Option<usize>) -> &'a str {
    if let Some(choice) = selected.and_then(|index| meta.models.get(index)) {
        return choice.name.as_str();
    }
    if !meta.model_label.is_empty() {
        return meta.model_label;
    }
    meta.model_id.map_or("", |id| id.as_str())
}

fn can_pick_model(meta: &Meta<'_>) -> bool {
    !meta.models.is_empty()
        || meta
            .harness
            .and_then(crate::runtime::model_id::CustomRule::for_harness)
            .is_some()
}

fn model_control(m: &Model, meta: &Meta<'_>) -> Option<El> {
    let selected = selected_model(meta);
    let current = selected.and_then(|index| meta.models.get(index));
    let name = model_name(meta, selected);
    let pickable = can_pick_model(meta);
    let seat = m.seat;
    if !pickable && meta.harness == Some(krad_domain::AgentPreset::Gateway) {
        return Some(
            toolbar_button(seat.key("chat-model"), "Gateway models", false)
                .min_w(0.)
                .shrink()
                .child(
                    label(
                        if name.is_empty() {
                            "Choose models…"
                        } else {
                            name
                        },
                        14.,
                        FG,
                    )
                    .min_w(0.)
                    .shrink()
                    .truncate_fade(),
                )
                .child(icon(CARET_DOWN, 10., DIM))
                .on_press(|s: &mut State| s.home.gateway_settings()),
        );
    }
    if name.is_empty() && !pickable {
        return None;
    }
    let caption = |item: El| {
        let name = if name.is_empty() {
            "Default model"
        } else {
            name
        };
        let item = match current {
            Some(choice)
                if !choice.provider.is_empty()
                    && (seat == Seat::Subagent || meta.panel_width.is_none()) =>
            {
                item.child(crate::ui::provider::mark(&choice.provider))
            }
            _ => item,
        };
        item.help(name.to_owned())
            .min_w(0.)
            .shrink()
            .child(label(name, 14., FG).min_w(0.).shrink().truncate_fade())
    };
    if !pickable {
        return Some(caption(pill(control(seat.key("chat-model")))));
    }
    let listed = !meta.models.is_empty();
    Some(
        caption(toolbar_button(
            seat.key("chat-model"),
            "Model",
            matches!(m.picker, Some(Picker::Model)),
        ))
        .child(icon(CARET_DOWN, 10., DIM))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let open = !matches!(seat.chat_mut(s).picker, Some(Picker::Model));
            seat.chat_mut(s).close_popovers();
            if !open {
                return;
            }
            seat.chat_mut(s).picker = Some(Picker::Model);
            if !listed {
                tx.focus(seat.key(picker::CUSTOM_MODEL), false);
            }
        }),
    )
}

pub(super) fn effort_mark(effort: Option<Effort>, levels: &[Effort]) -> El {
    let steps = levels.len().saturating_sub(1).max(1);
    let reached = effort.map_or(0, |effort| {
        let position = effort_position(Some(effort), levels);
        (position * EFFORT_BARS.len()).div_ceil(steps).max(1)
    });
    let mut mark = row().gap(1.5).h(EFFORT_MARK).items_end();
    for (index, height) in EFFORT_BARS.into_iter().enumerate() {
        let lit = index < reached;
        mark = mark.child(el().size(2.5, height).radius(1.).fill(ink(if lit {
            CONTROL_INK
        } else {
            EFFORT_UNLIT
        })));
    }
    mark
}

pub(super) fn effort_position(effort: Option<Effort>, levels: &[Effort]) -> usize {
    levels
        .iter()
        .position(|level| Some(*level) == effort)
        .unwrap_or_default()
}

pub(super) fn effort_label(effort: Option<Effort>) -> &'static str {
    effort.map_or(EFFORT_UNSET, Effort::label)
}

fn picker_face(item: El, tight: bool, mark: El, name: &str, lead: Option<El>) -> El {
    if tight {
        return item.w(TIGHT_CONTROL).px(0.).center().child(mark);
    }
    item.children(lead)
        .child(
            label(name, 14., CONTROL_INK)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .child(icon(CARET_DOWN, 10., DIM))
}

fn effort_control(m: &Model, meta: &Meta<'_>, tight: bool) -> El {
    let name = effort_label(meta.effort);
    let seat = m.seat;
    picker_face(
        toolbar_button(
            seat.key("chat-effort"),
            "Effort",
            matches!(m.picker, Some(Picker::Effort)),
        )
        .help(format!(
            "Effort: {}",
            meta.effort.map_or("Default", Effort::label)
        )),
        tight,
        effort_mark(meta.effort, meta.efforts),
        name,
        None,
    )
    .on_press(move |s: &mut State, tx: &mut Tx| {
        let open = !matches!(seat.chat_mut(s).picker, Some(Picker::Effort));
        seat.chat_mut(s).close_popovers();
        if open {
            seat.chat_mut(s).picker = Some(Picker::Effort);
            tx.focus(picker::effort_track(seat), false);
        }
    })
}

fn is_compact(meta: &Meta<'_>) -> bool {
    meta.panel_width.is_some_and(|width| width < ROOMY)
}

fn tight_toolbar(meta: &Meta<'_>) -> bool {
    let Some(width) = meta.panel_width else {
        return false;
    };
    if meta.harness.is_none() && meta.efforts.is_empty() && !modes::offers(meta) {
        return false;
    }
    let mut needed = 280.;
    if !meta.efforts.is_empty() {
        needed += 92.;
    }
    needed += modes::width(meta);
    if model_name(meta, selected_model(meta)).chars().count() > 12 {
        needed += 100.;
    }
    width < needed
}

fn composer_height(meta: &Meta<'_>) -> f32 {
    let toolbar = if is_compact(meta) {
        2. * (TOOLBAR_PADDING - TIGHT_PADDING)
    } else {
        0.
    };
    COMPOSER_HEIGHT - toolbar + attach::tray_height(meta)
}

fn switch_block(m: &Model, meta: &Meta<'_>) -> Option<&'static str> {
    if m.sending() {
        return Some("Wait until the message is sent");
    }
    (!meta.images.is_empty() || meta.attaching > 0).then_some("Remove the images first")
}

fn agent_control(mut bar: El, m: &Model, meta: &Meta<'_>) -> El {
    let compact = is_compact(meta);
    let seat = m.seat;
    if let Some(harness) = meta.harness.filter(|_| seat == Seat::Main) {
        let title = harness.display_name();
        let block = switch_block(m, meta);
        let mut agent = if let Some(reason) = block {
            pill(control(seat.key("chat-harness")))
                .help(format!("{title} · {reason} to continue with another agent"))
        } else {
            toolbar_button(
                seat.key("chat-harness"),
                "Continue with another agent",
                false,
            )
            .help(format!(
                "{title} · Continue with another agent in this session"
            ))
            .press_on_return()
            .on_press(|s: &mut State, tx: &mut Tx| s.home.switch_agent(None, tx))
        };
        if compact {
            agent = agent.px(3.).child(crate::ui::provider::mark(title));
        } else {
            agent = agent.child(label(title, 14., CONTROL_INK).max_w(96.).truncate_fade());
            if block.is_none() {
                agent = agent.child(icon(CARET_DOWN, 10., DIM));
            }
        }
        bar = bar.child(agent);
    }
    bar
}

fn composer_toolbar(m: &Model, busy: bool, meta: &Meta<'_>) -> El {
    let compact = is_compact(meta);
    let tight = tight_toolbar(meta);
    let mut bar = row()
        .w_full()
        .center_y()
        .gap(if compact { TIGHT_GAP } else { ROW_GAP });
    if meta.can_attach {
        bar = bar.child(attach::attach_button(m));
    }
    bar = agent_control(bar, m, meta);
    if let Some(model) = model_control(m, meta) {
        bar = bar.child(if compact { model.px(6.).gap(4.) } else { model });
    }
    if !meta.efforts.is_empty() {
        let picker = effort_control(m, meta, tight);
        bar = bar.child(if compact && !tight {
            picker.px(6.).gap(4.).min_w(0.).shrink()
        } else {
            picker
        });
    }
    if let Some(picker) = modes::control(m, meta, tight) {
        bar = bar.child(if compact && !tight {
            picker.px(6.).gap(4.).min_w(0.).shrink()
        } else {
            picker
        });
    }
    col()
        .w_full()
        .padding(if compact {
            TIGHT_PADDING
        } else {
            TOOLBAR_PADDING
        })
        .child(
            bar.child(spacer())
                .key(m.seat.key("chat-send-row"))
                .child(m.voice.control(m.sending(), m.seat))
                .child(send_controls(m, busy, Readiness::new(m, busy, meta))),
        )
}

fn composer(m: &Model, busy: bool, meta: &Meta<'_>) -> El {
    let seat = m.seat;
    let ready = Readiness::new(m, busy, meta);
    let mut input = super::pictures::field(text_input(&m.draft, TextStyle::new(14., 400.).lh(20.)))
        .key(seat.key(DRAFT))
        .label("Message")
        .read_only(m.pending)
        .on_edit(move |s: &mut State| &mut seat.chat_mut(s).draft)
        .on_input_key(move |s: &mut State, event, tx| keyboard(seat, s, event, ready, tx))
        .placeholder(
            if seat == Seat::Subagent {
                SUBAGENT_PLACEHOLDER
            } else if meta.panel_width.is_some() {
                "Ask anything, @ for context…"
            } else {
                PLACEHOLDER
            },
            ink(DIM),
        )
        .color(ink(FG))
        .h(INPUT_HEIGHT)
        .px(16.)
        .pt(12.);
    if meta.can_attach {
        input =
            input.on_input_paste(move |s: &mut State, content, _| attach::paste(seat, s, content));
    }
    let border = if meta.can_attach && m.drop_over {
        crate::ui::theme::wash().alpha(0.3)
    } else {
        crate::ui::theme::wash().alpha(0.12)
    };
    let mut face = col()
        .key(seat.key("chat-composer"))
        .w_full()
        .h(composer_height(meta))
        .padding(1.)
        .radius(FACE_RADIUS)
        .fill(ink(RAISED))
        .border(1., border);
    if let Some(tray) = attach::tray(m, meta) {
        face = face.child(tray);
    }
    face = face.child(input).child(composer_toolbar(m, busy, meta));
    if !meta.can_attach {
        return face;
    }
    face.on_drop_files(move |s: &mut State, files, _| attach::drop_files(seat, s, files))
        .accepts_extensions(&attach::IMAGE_EXTENSIONS)
        .on_drop_hover(move |s: &mut State, over, _| attach::drop_hover(seat, s, over))
}

fn worker_icon(kind: WorkerKind) -> El {
    match kind {
        WorkerKind::Running => ring(10., true),
        WorkerKind::Waiting => crate::ui::dot(AMBER),
        WorkerKind::Done => icon(WORKER_CHECK, 10., GREEN),
        WorkerKind::Error => crate::ui::dot(ERROR),
    }
}

const fn is_active(worker: &WorkerInfo) -> bool {
    matches!(worker.kind, WorkerKind::Running | WorkerKind::Waiting)
}

fn workers_strip(workers: &[WorkerInfo]) -> El {
    let mut list = col()
        .key("chat-workers")
        .max_h(WORKER_ROW_HEIGHT * 6.)
        .scroll(ScrollSpec::default())
        .w_full()
        .px(13.)
        .py(7.)
        .corners([10., 10., 0., 0.])
        .fill(ink(SURFACE))
        .border_sides([1., 1., 0., 1.], crate::ui::theme::wash().alpha(0.08));
    let active = workers
        .iter()
        .enumerate()
        .filter(|(_, worker)| is_active(worker));
    for (index, worker) in active {
        let target = worker.target.clone();
        list = list.child(
            row()
                .key(format!("chat-worker-{index}"))
                .h(WORKER_ROW_HEIGHT)
                .gap(10.)
                .center_y()
                .child(el().size(10., 10.).center().child(worker_icon(worker.kind)))
                .child(
                    label(&worker.name, 13., SOFT)
                        .grow(1.)
                        .w(0.)
                        .min_w(0.)
                        .truncate_fade(),
                )
                .child(label(&worker.status, 13., DIM).truncate_fade())
                .child(crate::ui::provider::mark(&worker.harness))
                .label(format!("Open {}", worker.name))
                .on_press(move |s: &mut State| s.home.show_worker(&target)),
        );
    }
    row().w_full().px(10.).child(list)
}

fn queued_strip(seat: Seat, queued: &[krad_domain::Prompt]) -> El {
    let mut list = col()
        .key(seat.key("chat-queued"))
        .max_h(QUEUED_ROW_HEIGHT * QUEUED_VISIBLE)
        .scroll(ScrollSpec::default())
        .w_full()
        .px(13.)
        .py(7.)
        .corners([10., 10., 0., 0.])
        .fill(ink(SURFACE))
        .border_sides([1., 1., 0., 1.], crate::ui::theme::wash().alpha(0.08));
    for (index, prompt) in queued.iter().enumerate() {
        list = list.child(
            row()
                .key(format!("{}-{index}", seat.key("chat-queued")))
                .w_full()
                .h(QUEUED_ROW_HEIGHT)
                .gap(10.)
                .center_y()
                .help(prompt.text.clone())
                .child(label(QUEUED, 12., DIM))
                .child(
                    label(prompt.text.lines().next().unwrap_or_default(), 13., SOFT)
                        .grow(1.)
                        .w(0.)
                        .min_w(0.)
                        .truncate_fade(),
                ),
        );
    }
    row().w_full().px(10.).child(list)
}

const fn ask_height(kind: &AskKind) -> Option<f32> {
    match kind {
        AskKind::Permission { .. } | AskKind::AcpPermission { .. } | AskKind::Url { .. } => None,
        AskKind::Questions(_) => Some(QUESTIONS_HEIGHT),
        AskKind::Plan { .. } => Some(PLAN_HEIGHT),
    }
}

fn dock_height(request: Option<&ChatAsk>, meta: &Meta<'_>) -> Option<f32> {
    match request.map(|request| &request.kind) {
        None => Some(composer_height(meta)),
        Some(kind) => ask_height(kind),
    }
}

pub(crate) fn ask_card(m: &Model, request: &ChatAsk, count: usize) -> El {
    permission(request, count, &m.response, ask_height(&request.kind))
}

fn subagent_request(m: &Model, ask: &SubagentAsk<'_>) -> El {
    let worker = ask.request.chat.clone();
    let mut card = col()
        .key("subagent-request")
        .w_full()
        .gap(6.)
        .pb(8.)
        .child(
            toolbar_button("subagent-request-open", "Open this subagent", false)
                .fill(Color::TRANSPARENT)
                .press_on_return()
                .child(label(format!("{} is asking", ask.name), 13., SOFT).truncate_fade())
                .on_press(move |s: &mut State| {
                    s.home.open_subagent(&worker);
                }),
        )
        .child(ask_card(m, ask.request, ask.count));
    if let Some(problem) = ask.problem {
        card = card.child(label(problem, 13., ERROR).wrap());
    }
    card
}

pub(crate) fn dock(m: &Model, busy: bool, asks: &[ChatAsk], meta: &Meta<'_>) -> El {
    let height = dock_height(asks.first(), meta);
    let seat = m.seat;
    let motion = if asks.is_empty() {
        crate::ui::motion::MORPH_EXIT
    } else {
        crate::ui::motion::MORPH
    };
    let face = if let Some(request) = asks.first() {
        permission(request, asks.len(), &m.response, height)
    } else {
        composer(m, busy, meta)
    };
    let mut container = col().w_full().max_w(COMPOSER_WIDTH);
    if let Some(ask) = meta.subagent_ask.filter(|_| asks.is_empty()) {
        container = container.child(subagent_request(m, &ask));
    }
    if meta.workers.iter().any(is_active) {
        container = container.child(workers_strip(meta.workers));
    }
    if !meta.queued.is_empty() {
        container = container.child(queued_strip(seat, meta.queued));
    }
    let shell = col().key(m.seat.key("composer-face")).w_full();
    let shell = match height {
        Some(height) => shell.animated_height(height, motion),
        None => shell.animated_height_auto(true, motion),
    };
    container = container.child(shell.clip_rounded(FACE_RADIUS).child(face));
    if !asks.is_empty() {
        return container;
    }
    match picker::picker(m, meta) {
        Some(popover) => {
            container.child(popover.modal_tx(true, move |s: &mut State, tx: &mut Tx| {
                seat.chat_mut(s).close_popovers();
                tx.focus(seat.key(DRAFT), false);
            }))
        }
        None => container.children(suggest::menu(
            &m.suggest,
            suggest::Surface::Chat(seat),
            meta.panel_width
                .unwrap_or(COMPOSER_WIDTH)
                .min(COMPOSER_WIDTH),
        )),
    }
}

mod attach;
mod modes;
mod picker;
pub(crate) use attach::{
    format_label, pasted, pick_images, Offer, ATTACH_HELP, ATTACH_LABEL, IMAGE_EXTENSIONS,
};
#[cfg(test)]
mod tests;
