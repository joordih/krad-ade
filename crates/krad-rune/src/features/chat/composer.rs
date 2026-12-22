use super::{
    permission, ring, suggest, ComposerAction, Meta, Model, Picker, SubagentAsk, WorkerInfo,
    WorkerKind, COMPOSER_HEIGHT, COMPOSER_WIDTH, DARK, DISABLED, ERROR, GREEN, LIGHT, PLAN_HEIGHT,
    SURFACE,
};
use crate::{
    ui::tokens::{icon, ink, label, DIM, FG, RAISED, SOFT},
    State,
};
use krad_domain::{AskKind, Effort, PermissionMode};
use krad_protocol::ChatAsk;
use rune::{col, el, row, spacer, text_input, El, Key, KeyEvent, Mods, ScrollSpec, TextStyle, Tx};

const QUESTIONS_HEIGHT: f32 = 372.;
const WORKER_ROW_HEIGHT: f32 = 26.;
const ROW_GAP: f32 = 4.;
const CONTROL_HEIGHT: f32 = 32.;
const INPUT_HEIGHT: f32 = 56.;
const AMBER: u32 = 0xf2_cf76;
const CONTROL_INK: u32 = 0xdb_dbdb;
const WORKER_CHECK: &str = "m1.5 5.5 2.2 2.2L8.5 2.5";
const TIGHT_CONTROL: f32 = 24.;
const EFFORT_MARK: f32 = 13.;
const EFFORT_BARS: [f32; 4] = [4., 7., 10., 13.];
const CARET_DOWN: &str = "m2.5 4 2.5 2.5L7.5 4";
const PLUS: &str = "M8 3v10M3 8h10";
const SEND_ARROW: &str = "M7 11.5v-9M3 6.5l4-4 4 4";
const PLACEHOLDER: &str = "Ask anything, / for commands, @ for context...";
pub(crate) const DRAFT: &str = "chat-draft";
pub(super) const PERMISSION_MODES: [PermissionMode; 4] = [
    PermissionMode::Manual,
    PermissionMode::AcceptEdits,
    PermissionMode::Plan,
    PermissionMode::Auto,
];

pub(super) fn permission_mode_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Manual => "Manual",
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Plan => "Plan",
        PermissionMode::Auto => "Auto",
        PermissionMode::DontAsk => "Don't ask",
        PermissionMode::BypassPermissions => "Bypass",
    }
}

#[derive(Clone, Copy, Debug)]
struct Readiness {
    busy: bool,
    images: bool,
    attaching: bool,
}

impl Readiness {
    const fn new(busy: bool, meta: &Meta<'_>) -> Self {
        Self {
            busy,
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

fn submit(s: &mut State, ready: Readiness, tx: &mut Tx) {
    s.home.chat.close_popovers();
    if !s.home.chat.can_submit(ready) {
        return;
    }
    let text = s.home.chat.outgoing_text();
    if s.home.submit(text) {
        s.home.chat.attachment_owner = std::sync::Arc::default();
        s.home.chat.pending = true;
    }
    tx.focus(DRAFT, false);
}

fn keyboard(s: &mut State, event: &KeyEvent, ready: Readiness, tx: &mut Tx) -> bool {
    if s.home.chat.picker.is_none() && suggest::key(s, suggest::Surface::Chat, event, tx) {
        return true;
    }
    if event.key == Key::Escape {
        return s.home.chat.close_popovers();
    }
    if event.key != Key::Enter || event.mods != Mods::default() {
        return false;
    }
    submit(s, ready, tx);
    true
}

fn control(key: &'static str) -> El {
    row()
        .key(key)
        .h(CONTROL_HEIGHT)
        .px(8.)
        .gap(6.)
        .radius(6.)
        .center_y()
}

fn toolbar_button(key: &'static str, title: &'static str, active: bool) -> El {
    let mut item = control(key)
        .label(title)
        .role("button")
        .focusable(true)
        .hover_fill(crate::ui::theme::wash().alpha(0.06));
    if active {
        let fill = crate::ui::theme::wash().alpha(0.1);
        item = item.fill(fill).hover_fill(fill);
    }
    item
}

fn send_button(m: &Model, ready: Readiness) -> El {
    if ready.busy {
        return row()
            .key("chat-stop")
            .label("Stop")
            .role("button")
            .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
            .radius(8.)
            .center()
            .fill(ink(LIGHT))
            .focusable(true)
            .child(el().size(10., 10.).radius(2.).fill(ink(DARK)))
            .on_press(|s: &mut State| s.home.interrupt());
    }
    let enabled = m.can_submit(ready);
    let mut button = row()
        .key("chat-send")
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
            .on_press(move |s: &mut State, tx: &mut Tx| submit(s, ready, tx));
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
    let pickable =
        can_pick_model(meta) && !matches!(m.team_status, Some(super::TeamStatus::Working(_)));
    if !pickable && meta.harness == Some(krad_domain::AgentPreset::Gateway) {
        return Some(
            toolbar_button("chat-model", "Gateway models", false)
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
            Some(choice) if meta.panel_width.is_none() && !choice.provider.is_empty() => {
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
        return Some(caption(control("chat-model")));
    }
    let initial = selected.unwrap_or_default();
    let listed = !meta.models.is_empty();
    Some(
        caption(toolbar_button(
            "chat-model",
            "Model",
            matches!(m.picker, Some(Picker::Model(_))),
        ))
        .child(icon(CARET_DOWN, 10., DIM))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let open = !matches!(s.home.chat.picker, Some(Picker::Model(_)));
            s.home.chat.close_popovers();
            if !open {
                return;
            }
            s.home.chat.picker = Some(Picker::Model(initial));
            if !listed {
                tx.focus(picker::CUSTOM_MODEL, false);
            }
        }),
    )
}

fn effort_mark(position: usize) -> El {
    let reached = (position * EFFORT_BARS.len()).div_ceil(Effort::ALL.len() - 1);
    let mut mark = row().gap(1.5).h(EFFORT_MARK).items_end();
    for (index, height) in EFFORT_BARS.into_iter().enumerate() {
        let lit = index < reached.max(1);
        mark = mark.child(el().size(2.5, height).radius(1.).fill(ink(if lit {
            CONTROL_INK
        } else {
            DISABLED
        })));
    }
    mark
}

const fn mode_mark(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "M4 3H12M4 8H12M4 13H9",
        PermissionMode::AcceptEdits => "M10.5 3L13 5.5L6 12.5L3 13L3.5 10Z",
        _ => "M8 2L13 4V8C13 11 11 13 8 14C5 13 3 11 3 8V4Z",
    }
}

fn picker_face(item: El, tight: bool, mark: El, name: &'static str) -> El {
    if tight {
        return item.w(TIGHT_CONTROL).px(0.).center().child(mark);
    }
    item.child(
        label(name, 14., CONTROL_INK)
            .min_w(0.)
            .shrink()
            .truncate_fade(),
    )
    .child(icon(CARET_DOWN, 10., DIM))
}

fn effort_control(m: &Model, effort: Effort, tight: bool) -> El {
    let initial = Effort::ALL
        .iter()
        .position(|candidate| *candidate == effort)
        .unwrap_or_default();
    picker_face(
        toolbar_button(
            "chat-effort",
            "Effort",
            matches!(m.picker, Some(Picker::Effort(_))),
        )
        .help(format!("Effort: {}", effort.label())),
        tight,
        effort_mark(initial),
        effort.label(),
    )
    .on_press(move |s: &mut State| {
        let open = !matches!(s.home.chat.picker, Some(Picker::Effort(_)));
        s.home.chat.close_popovers();
        if open {
            s.home.chat.picker = Some(Picker::Effort(initial));
        }
    })
}

fn mode_control(m: &Model, mode: PermissionMode, tight: bool) -> El {
    let initial = PERMISSION_MODES
        .iter()
        .position(|candidate| *candidate == mode)
        .unwrap_or_default();
    picker_face(
        toolbar_button(
            "chat-mode",
            "Permission mode",
            matches!(m.picker, Some(Picker::Mode(_))),
        )
        .help(format!("Permission mode: {}", permission_mode_label(mode))),
        tight,
        icon(mode_mark(mode), 16., SOFT),
        permission_mode_label(mode),
    )
    .on_press(move |s: &mut State| {
        let open = !matches!(s.home.chat.picker, Some(Picker::Mode(_)));
        s.home.chat.close_popovers();
        if open {
            s.home.chat.picker = Some(Picker::Mode(initial));
        }
    })
}

fn tight_toolbar(meta: &Meta<'_>) -> bool {
    let Some(width) = meta.panel_width else {
        return false;
    };
    if meta.harness.is_none() && meta.effort.is_none() && meta.permission_mode.is_none() {
        return false;
    }
    let mut needed = 280.;
    if meta.effort.is_some() {
        needed += 92.;
    }
    if let Some(mode) = meta.permission_mode {
        needed += match mode {
            PermissionMode::AcceptEdits => 114.,
            _ => 92.,
        };
    }
    if model_name(meta, selected_model(meta)).chars().count() > 12 {
        needed += 100.;
    }
    width < needed
}

fn composer_height(meta: &Meta<'_>) -> f32 {
    COMPOSER_HEIGHT + attach::tray_height(meta)
}

fn agent_control(mut bar: El, m: &Model, busy: bool, meta: &Meta<'_>) -> El {
    let compact = meta.panel_width.is_some();
    if let Some(harness) = meta.harness {
        let title = harness.display_name();
        let enabled = !busy && !m.sending() && meta.images.is_empty() && meta.attaching == 0;
        let mut agent = if enabled {
            toolbar_button("chat-harness", "Continue with another agent", false)
                .help(format!(
                    "{title} · Continue with another agent in this session"
                ))
                .press_on_return()
                .on_press(|s: &mut State, tx: &mut Tx| s.home.switch_agent(tx))
        } else {
            control("chat-harness").help(title)
        };
        if compact {
            agent = agent.px(3.).child(crate::ui::provider::mark(title));
        } else {
            agent = agent.child(label(title, 14., CONTROL_INK).max_w(96.).truncate_fade());
            if enabled {
                agent = agent.child(icon(CARET_DOWN, 10., DIM));
            }
        }
        bar = bar.child(agent);
    }
    bar
}

fn composer_toolbar(m: &Model, busy: bool, meta: &Meta<'_>) -> El {
    let compact = meta.panel_width.is_some();
    let tight = tight_toolbar(meta);
    let mut bar = row().w_full().center_y().gap(if tight {
        0.
    } else if compact {
        2.
    } else {
        ROW_GAP
    });
    if meta.can_attach {
        bar = bar.child(attach::attach_button(m));
    }
    bar = agent_control(bar, m, busy, meta);
    if let Some(model) = model_control(m, meta) {
        bar = bar.child(if compact { model.px(4.).gap(3.) } else { model });
    }
    if let Some(effort) = meta.effort {
        let picker = effort_control(m, effort, tight);
        bar = bar.child(if compact && !tight {
            picker.px(4.).gap(3.).min_w(0.).shrink()
        } else {
            picker
        });
    }
    if let Some(mode) = meta.permission_mode {
        let picker = mode_control(m, mode, tight);
        bar = bar.child(if compact && !tight {
            picker.px(4.).gap(3.).min_w(0.).shrink()
        } else {
            picker
        });
    }
    if meta.harness.is_some() {
        bar = bar.child(team_control(m, compact, tight));
    }
    col().w_full().padding(8.).child(
        bar.child(spacer())
            .key("chat-send-row")
            .child(m.voice.control(m.sending()))
            .child(send_button(m, Readiness::new(busy, meta))),
    )
}

fn team_control(m: &Model, compact: bool, tight: bool) -> El {
    let name = m
        .team
        .as_ref()
        .map_or("Orchestrator", |profile| profile.name.as_str());
    let team = toolbar_button("chat-team", "Orchestrator", m.team.is_some())
        .help(name.to_owned())
        .press_on_return()
        .child(icon(
            "M8 3v5M3 11V8h10v3M6 1h4v3H6zM1 11h4v3H1zM11 11h4v3h-4z",
            16.,
            SOFT,
        ))
        .on_press(|s: &mut State| s.home.open_team());
    if tight {
        return team.w(TIGHT_CONTROL).px(0.).center();
    }
    if m.team.is_some() && !compact {
        return team.child(label(name, 13., SOFT).max_w(86.).truncate_fade());
    }
    team
}

fn composer(m: &Model, busy: bool, meta: &Meta<'_>) -> El {
    let ready = Readiness::new(busy, meta);
    let mut input = super::pictures::field(text_input(&m.draft, TextStyle::new(14., 400.).lh(20.)))
        .key(DRAFT)
        .label("Message")
        .read_only(m.pending)
        .on_edit(|s: &mut State| &mut s.home.chat.draft)
        .on_input_key(move |s: &mut State, event, tx| keyboard(s, event, ready, tx))
        .placeholder(
            if meta.panel_width.is_some() {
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
        input = input.on_input_paste(|s: &mut State, content, _| attach::paste(s, content));
    }
    let border = if meta.can_attach && m.drop_over {
        crate::ui::theme::wash().alpha(0.3)
    } else {
        crate::ui::theme::wash().alpha(0.1)
    };
    let mut face = col()
        .key("chat-composer")
        .w_full()
        .h(composer_height(meta))
        .padding(1.)
        .radius(10.)
        .fill(ink(RAISED))
        .border(1., border);
    if let Some(tray) = attach::tray(m, meta) {
        face = face.child(tray);
    }
    face = face.child(input).child(composer_toolbar(m, busy, meta));
    if !meta.can_attach {
        return face;
    }
    face.on_drop_files(|s: &mut State, files, _| attach::drop_files(s, files))
        .accepts_extensions(&attach::IMAGE_EXTENSIONS)
        .on_drop_hover(|s: &mut State, over, _| attach::drop_hover(s, over))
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

pub(super) fn dock(m: &Model, busy: bool, asks: &[ChatAsk], meta: &Meta<'_>) -> El {
    let height = dock_height(asks.first(), meta);
    let motion = if asks.is_empty() {
        crate::ui::motion::MORPH_EXIT
    } else {
        crate::ui::motion::MORPH
    };
    let face = if let Some(request) = asks.first() {
        permission(request, asks.len(), &m.response, height)
    } else {
        composer(
            m,
            busy || matches!(m.team_status, Some(super::TeamStatus::Working(_))),
            meta,
        )
    };
    let mut container = col().w_full().max_w(COMPOSER_WIDTH);
    if let Some(ask) = meta.subagent_ask.filter(|_| asks.is_empty()) {
        container = container.child(subagent_request(m, &ask));
    }
    if meta.workers.iter().any(is_active) {
        container = container.child(workers_strip(meta.workers));
    }
    let shell = col().key("composer-face").w_full();
    let shell = match height {
        Some(height) => shell.animated_height(height, motion),
        None => shell.animated_height_auto(true, motion),
    };
    container = container.child(shell.clip_rounded(10.).child(face));
    if !asks.is_empty() {
        return container;
    }
    match picker::picker(m, meta) {
        Some(popover) => container.child(popover.modal_tx(true, |s: &mut State, tx: &mut Tx| {
            s.home.chat.close_popovers();
            tx.focus(DRAFT, false);
        })),
        None => container.children(suggest::menu(
            &m.suggest,
            suggest::Surface::Chat,
            meta.panel_width
                .unwrap_or(COMPOSER_WIDTH)
                .min(COMPOSER_WIDTH),
        )),
    }
}

mod attach;
mod picker;
pub(crate) use attach::{
    format_label, pasted, pick_images, Offer, ATTACH_HELP, ATTACH_LABEL, IMAGE_EXTENSIONS,
};
#[cfg(test)]
mod tests;
