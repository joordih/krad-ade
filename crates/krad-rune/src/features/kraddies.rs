mod actions;
mod sidebar;
use detail::detail;
use sidebar::{notice_banner, sidebar};
pub(crate) mod adapter;
mod automations;
mod detail;
mod profile;
mod project;

use crate::{
    runtime::profile::{KraddieRecord, Profile},
    ui::widgets::{
        button, c, font, label, medium, panel, small, space, BAD, FG, GOOD, INSET, MUTED, SELECTED,
        SUB,
    },
    Page, State,
};
use automations::{automations, kraddie_routines, new_automation_sheet, sheet};
use krad_domain::{
    AgentPreset, Automation, AutomationKey, BodyStyle, CanvasPoint, DigestId, HeatMetric,
    IntervalMinutes, Kraddie, KraddieCompass, KraddieDesign, KraddieId, KraddieMood,
    KraddieOutcome, KraddieSchedule, KraddieWorkspace, LocalMoment, MemoryLine, Switch, TimeOfDay,
    Trigger, Weekdays, CANVAS_SIZE,
};
use krad_store::ShelvedAutomation;
use rune::{col, row, text, tok::Family, El, Icon, ScrollSpec, TextEdit};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::SystemTime,
};

const HEAT: [u32; 5] = [0x1f_1f_1f, 0x22_39_2a, 0x2c_6b_3f, 0x49_c9_70, 0x96_e3_a6];
const SIDEBAR_WIDE: f32 = 240.;
const SIDEBAR_MEDIUM: f32 = 180.;
const SIDEBAR_COMPACT: f32 = 68.;
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3600;
const DEFAULT_HOUR: u8 = 3;
const DEFAULT_MINUTE: u8 = 0;
const HOUR_MINUTES: u32 = 60;
pub(super) const MANUAL_ONLY: &str = "Manual runs only";
pub(super) const TRIGGERS_NOT_IN_RUNE: &str = "Saved triggers don't run in Rune";
pub(super) const NEW_AUTOMATION_STARTS_OFF: &str = "Starts off · run it with Run now";

pub(super) const HARNESSES: [AgentPreset; 4] = [
    AgentPreset::ClaudeCode,
    AgentPreset::Codex,
    AgentPreset::Opencode,
    AgentPreset::Gateway,
];

static PLUS_ICON: Icon = Icon::svg(
    "kraddie-plus",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="M8 3v10M3 8h10"/></svg>"#,
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    OpenChat(KraddieId),
    RunRounds(KraddieId),
    SwitchAutomation {
        automation: AutomationKey,
        switch: Switch,
    },
    RunAutomation(AutomationKey),
    ForgetMemory {
        kraddie: KraddieId,
        line: MemoryLine,
    },
    SaveCompass {
        kraddie: KraddieId,
        compass: KraddieCompass,
    },
    SaveKraddie {
        kraddie: Box<Kraddie>,
        replaced: Option<KraddieId>,
    },
    CreateAutomation {
        kraddie: KraddieId,
        automation: Box<Automation>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TriggerPreset {
    #[default]
    Manual,
    DailyThreeAm,
    EveryHour,
    GitChanged,
}

impl TriggerPreset {
    pub(super) const ALL: [Self; 4] = [
        Self::Manual,
        Self::DailyThreeAm,
        Self::EveryHour,
        Self::GitChanged,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::DailyThreeAm => "Daily 03:00",
            Self::EveryHour => "Every 1 h",
            Self::GitChanged => "Git changed",
        }
    }

    pub(super) fn trigger(self) -> Trigger {
        match self {
            Self::Manual => Trigger::Manual,
            Self::DailyThreeAm => {
                TimeOfDay::new(DEFAULT_HOUR, DEFAULT_MINUTE).map_or(Trigger::Manual, |time| {
                    Trigger::Schedule {
                        schedule: KraddieSchedule::At {
                            time,
                            days: Weekdays::EVERY_DAY,
                        },
                    }
                })
            }
            Self::EveryHour => {
                IntervalMinutes::try_from(HOUR_MINUTES).map_or(Trigger::Manual, |minutes| {
                    Trigger::Schedule {
                        schedule: KraddieSchedule::Every { minutes },
                    }
                })
            }
            Self::GitChanged => Trigger::App {
                event: krad_domain::AppTrigger::GitChanged,
            },
        }
    }
}

pub(super) struct NewKraddieForm {
    workspace: Option<KraddieWorkspace>,
    pub(super) name: TextEdit,
    pub(super) harness: AgentPreset,
    pub(super) style: BodyStyle,
    pub(super) error: Option<String>,
}

impl Default for NewKraddieForm {
    fn default() -> Self {
        Self {
            workspace: None,
            name: TextEdit::new(""),
            harness: AgentPreset::ClaudeCode,
            style: BodyStyle::default(),
            error: None,
        }
    }
}

pub(super) struct StudioForm {
    pub(super) original: Kraddie,
    pub(super) name: TextEdit,
    pub(super) harness: AgentPreset,
    pub(super) style: BodyStyle,
    pub(super) bio: TextEdit,
    pub(super) original_bio: String,
    pub(super) error: Option<String>,
}

pub(super) struct CompassEdit {
    pub(super) kraddie: KraddieId,
    pub(super) draft: TextEdit,
    pub(super) error: Option<String>,
}

pub(super) struct NewAutomationForm {
    pub(super) owner: KraddieId,
    pub(super) name: TextEdit,
    pub(super) trigger: TriggerPreset,
    pub(super) instructions: TextEdit,
    pub(super) error: Option<String>,
}

impl NewAutomationForm {
    fn new(owner: KraddieId) -> Self {
        Self {
            owner,
            name: TextEdit::new(""),
            trigger: TriggerPreset::Manual,
            instructions: TextEdit::new(""),
            error: None,
        }
    }
}

enum RoundStatus {
    Quiet,
    Run(KraddieOutcome),
}

impl RoundStatus {
    fn label(&self) -> &str {
        match self {
            Self::Quiet => "Nothing to suggest",
            Self::Run(outcome) => outcome.label(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Model {
    selected: Option<KraddieId>,
    tab: usize,
    metric: HeatMetric,
    digest: Option<(KraddieId, DigestId)>,
    sheet: Option<AutomationKey>,
    live: Option<Vec<KraddieRecord>>,
    actions: VecDeque<Action>,
    switch_overrides: HashMap<AutomationKey, Switch>,
    forgotten: HashSet<(KraddieId, usize, String)>,
    running: HashSet<AutomationKey>,
    rounds: HashMap<KraddieId, RoundStatus>,
    compass_overrides: HashMap<KraddieId, KraddieCompass>,
    compass_edit: Option<CompassEdit>,
    studio: Option<StudioForm>,
    creating_kraddie: Option<NewKraddieForm>,
    creating_automation: Option<NewAutomationForm>,
    notice: Option<String>,
}

impl Model {
    fn detail<'a>(
        &self,
        records: &'a [KraddieRecord],
    ) -> Option<(&'a KraddieRecord, &'a ShelvedAutomation)> {
        let key = self.sheet.as_ref()?;
        let owner = records.iter().find(|r| r.person.id() == key.kraddie)?;
        let routine = owner
            .routines
            .iter()
            .find(|r| r.automation.id == key.automation)?;
        Some((owner, routine))
    }
}

pub(super) fn caption(value: impl Into<String>, size: f32, ink: u32) -> El {
    text(value.into()).font(font(size, 400.)).color(c(ink))
}

pub(super) fn mono_text(value: impl Into<String>, size: f32, ink: u32) -> El {
    text(value.into())
        .font(font(size, 400.).family(Family::Mono))
        .color(c(ink))
}

pub(super) fn scroll() -> El {
    col().grow(1.).min_h(0.).scroll(ScrollSpec::default())
}

pub(super) fn accent_ink(record: &KraddieRecord) -> u32 {
    record
        .person
        .design
        .palette
        .get(1)
        .or_else(|| record.person.design.palette.first())
        .map_or(GOOD, |color| color.hex())
}

pub(super) fn accent_bg(record: &KraddieRecord) -> u32 {
    let hex = accent_ink(record);
    let blend = |shift: u32| {
        let ch = (hex >> shift) & 0xff;
        ((ch * 62 + 0x08 * 193) / 255) & 0xff
    };
    (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

pub(super) fn relative_stamp(when: SystemTime, now: LocalMoment) -> String {
    if let Ok(elapsed) = now.at.duration_since(when) {
        let secs = elapsed.as_secs();
        if secs < SECONDS_PER_MINUTE {
            return "just now".to_owned();
        }
        if secs < SECONDS_PER_HOUR {
            return format!("{}m ago", secs / SECONDS_PER_MINUTE);
        }
    }
    let zoned = now.offset.zoned(when);
    match (now.date() - zoned.date_naive()).num_days() {
        0 => zoned.format("%H:%M").to_string(),
        1 => "yesterday".to_owned(),
        days @ 2..=6 => format!("{days} days ago"),
        _ => zoned.format("%d %b").to_string(),
    }
}

fn mood(record: &KraddieRecord) -> KraddieMood {
    let last = record
        .routines
        .iter()
        .filter_map(|r| r.history.latest())
        .max_by_key(|r| r.started);
    KraddieMood::of_run(None, last.map(|run| &run.outcome))
}

pub(super) fn avatar_design(design: &KraddieDesign, current: KraddieMood, size: f32) -> El {
    crate::ui::widgets::pixel_art(CANVAS_SIZE, size, |x, y| {
        design
            .pixel(CanvasPoint { x, y }, current)
            .map(krad_domain::KraddieColor::hex)
    })
}

pub(super) fn avatar(record: &KraddieRecord, size: f32) -> El {
    avatar_design(&record.person.design, mood(record), size)
}

pub(super) fn has_saved_triggers(record: &KraddieRecord) -> bool {
    record.person.settings.rounds.switch.is_on()
        || record.routines.iter().any(|routine| {
            routine
                .automation
                .triggers
                .iter()
                .any(|trigger| !matches!(trigger, Trigger::Manual))
        })
}

pub(crate) fn view(m: &Model, p: &Profile, page: Page, width: f32) -> El {
    let records = m.records(p);
    let mut body = row().grow(1.).min_w(0.).h_full().gap(8.);
    if page == Page::Automations {
        body = body
            .key("automations-body")
            .child(automations(m, records, width));
    } else {
        let sidebar_width = if width < 760. {
            SIDEBAR_COMPACT
        } else if width < 940. {
            SIDEBAR_MEDIUM
        } else {
            SIDEBAR_WIDE
        };
        let content = if let Some(form) = &m.creating_kraddie {
            profile::new_kraddie_panel(form, p)
        } else {
            records.get(m.selected_index(records)).map_or_else(
                || col().padding(20.).child(small("No saved Kraddies")),
                |r| detail(m, r, width - sidebar_width - 8., p),
            )
        };
        body = body
            .key("kraddies-body")
            .child(sidebar(m, records, sidebar_width))
            .child(
                panel()
                    .grow(1.)
                    .min_w(0.)
                    .clip_rounded(crate::ui::island::PANEL_RADIUS)
                    .child(content),
            );
    }
    if let Some((owner, routine)) = m.detail(records) {
        body = body.child(sheet(m, owner, routine, width));
    } else if let Some(form) = &m.creating_automation {
        body = body.child(new_automation_sheet(form, records, width));
    }
    match &m.notice {
        Some(message) => col()
            .grow(1.)
            .min_w(0.)
            .h_full()
            .gap(8.)
            .child(notice_banner(message))
            .child(body.min_h(0.)),
        None => body,
    }
}
