mod accounts;
mod connect;
mod context_windows;
mod extensions;
mod fonts;
mod harnesses;
mod icons;
pub(crate) mod mcp;
mod preferences;
mod runners;
pub(crate) mod skills;
#[cfg(test)]
mod tests;
mod view;
use context_windows as windows;
pub(crate) use extensions::ProgramAsk;
pub(crate) use view::view;
use view::visible;
pub(crate) mod adapter;
pub(crate) mod defaults;
pub(crate) mod gateway;
mod summaries;
mod sync;
mod themes;

use crate::{
    shell::SettingsPage,
    ui::widgets::{c, font, hair, label, strip, WHITE},
    ui::widgets::{GOOD, MUTED, SUB},
    State,
};
use adapter::Integration;
use defaults::{defaults_rows, Defaults};
#[cfg(test)]
use krad_domain::HarnessHealth;
#[cfg(test)]
use krad_domain::SignIn;
use krad_domain::{
    AcpAgentId, AgentPreset, EnvironmentName, FontSize, GatewayUrl, Host, ScaleStep, Settings,
    TimeOfDay,
};
use krad_protocol::{
    GatewayState, HarnessCheck, HarnessChecked, HarnessSpot, HealthPlace, RunnerCommand,
};
use rune::{col, el, icon, El, Icon, TextEdit};
use std::{collections::VecDeque, io::ErrorKind};
use summaries::{
    appearance_label, cycle_finished, cycle_permissions, finished_label, material_label,
    next_appearance, next_material, next_sound, permissions_label, sections, sound_label, Control,
    Section,
};
pub(crate) use sync::Access;
use sync::{status_bar, IntegrationView};

const SIDEBAR: f32 = 240.;
const CONTENT: f32 = 832.;
const GUTTER: f32 = 48.;
const GENERAL: usize = 0;
const APPEARANCE: usize = 1;
const HARNESSES: usize = 2;
const GATEWAY: usize = 4;
const MCP_SERVERS: usize = 5;
const SKILLS: usize = 6;
const EXTENSIONS: usize = 9;
const KRAD_CONNECT: usize = 10;
const CLOUD_RUNNERS: usize = 12;
const NOTIFICATIONS: usize = 14;
const TERMINAL: usize = 15;
const HOVER: u32 = 0xffff_ff0f;
const INPUT_BORDER: u32 = 0xffff_ff1a;
const HARNESS_MARK_BG: u32 = 0x2e_2e_2e;
const DEFAULT_CODE_FONT_SIZE: u8 = 13;
const INTEGRATION_DETAIL: &str =
    "Teaches Claude Code, Codex and opencode the agents bus through the krad skill";

static BACK: Icon = Icon::svg(
    "live-settings-back",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="M13 8H3m4-4L3 8l4 4"></path></svg>"#,
);
static CHEVRON: Icon = Icon::svg(
    "live-settings-chevron",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 6 4 4 4-4"/></svg>"#,
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Subscribe,
    Save(Box<Settings>),
    CheckHealth(HarnessSpot),
    CheckGateway(Option<GatewayUrl>),
    ListModels(HarnessSpot, AgentPreset),
    IntegrationStatus,
    InstallIntegration,
    Runner(RunnerCommand),
    Connect(crate::runtime::connect::Order),
    AcpAuthStatus {
        spot: HarnessSpot,
        agent: AcpAgentId,
    },
    AcpLogout {
        spot: HarnessSpot,
        agent: AcpAgentId,
    },
}

#[derive(PartialEq, Eq)]
enum SaveStatus {
    Idle,
    Confirmed,
    Conflict,
    Failed,
}

pub(crate) struct Model {
    pub(crate) settings: Settings,
    saved: Settings,
    submitted: Option<Box<Settings>>,
    access: Access,
    problem: Option<String>,
    sections: Vec<Section>,
    selected: usize,
    query: TextEdit,
    quiet_start: TextEdit,
    quiet_end: TextEdit,
    health: Vec<HarnessChecked>,
    remote: Option<(EnvironmentName, Host)>,
    gateway: GatewayState,
    windows: windows::Windows,
    integration: IntegrationView,
    checking_health: bool,
    extensions: extensions::Browser,
    installer: Box<extensions::Installer>,
    uncommitted: Option<Box<Settings>>,
    themes: themes::Browser,
    fonts: fonts::Picker,
    icons: icons::Picker,
    library: Box<skills::Library>,
    mcp: Box<mcp::Servers>,
    runners: Box<runners::Runners>,
    connect: Box<connect::Phones>,
    defaults: Defaults,
    accounts: Box<accounts::Accounts>,
    save_status: SaveStatus,
    pending: VecDeque<Action>,
}

impl Model {
    pub(crate) fn from_settings(settings: Settings) -> Self {
        let mut model = Self {
            saved: settings.clone(),
            settings,
            submitted: None,
            access: Access::Connecting,
            problem: None,
            sections: Vec::new(),
            selected: GENERAL,
            query: TextEdit::new(""),
            quiet_start: TextEdit::new(""),
            quiet_end: TextEdit::new(""),
            health: Vec::new(),
            remote: None,
            gateway: GatewayState::default(),
            windows: windows::Windows::default(),
            integration: IntegrationView::Unknown,
            checking_health: false,
            extensions: extensions::Browser::default(),
            installer: Box::default(),
            uncommitted: None,
            themes: themes::Browser::default(),
            fonts: fonts::Picker::default(),
            icons: icons::Picker::default(),
            library: Box::default(),
            mcp: Box::default(),
            runners: Box::default(),
            connect: Box::default(),
            defaults: Defaults::default(),
            accounts: Box::default(),
            save_status: SaveStatus::Idle,
            pending: VecDeque::from([Action::Subscribe]),
        };
        model.refresh();
        model
    }

    #[cfg(any(test, debug_assertions))]
    pub(crate) fn sample(settings: Settings) -> Self {
        let mut model = Self::from_settings(settings);
        model.pending.clear();
        model.access = Access::Live;
        model.installer.secrets = krad_store::Secrets::in_memory();
        model.sample_library(skills::samples());
        model
    }

    fn refresh(&mut self) {
        self.windows.sync(&self.settings.gateway);
        self.sections = sections(&self.settings);
        self.sync_text_inputs();
    }

    pub(crate) fn applied(&self) -> &Settings {
        &self.saved
    }

    fn sync_text_inputs(&mut self) {
        let start = self.settings.attention.quiet_hours.start.to_string();
        if self.quiet_start.text != start {
            self.quiet_start = TextEdit::new(&start);
        }
        let end = self.settings.attention.quiet_hours.end.to_string();
        if self.quiet_end.text != end {
            self.quiet_end = TextEdit::new(&end);
        }
    }

    fn clear_confirmation(&mut self) {
        if self.save_status == SaveStatus::Confirmed {
            self.save_status = SaveStatus::Idle;
        }
    }

    fn editable(&self) -> bool {
        self.live() && self.submitted.is_none()
    }

    fn toggle_quiet_hours(&mut self) {
        self.mutate(|settings| {
            let quiet = &mut settings.attention.quiet_hours;
            quiet.switch = quiet.switch.toggled();
        });
    }

    fn mutate(&mut self, edit: impl FnOnce(&mut Settings)) {
        if !self.editable() {
            return;
        }
        edit(&mut self.settings);
        self.clear_confirmation();
        self.refresh();
    }

    fn edit_text(&mut self, edit: impl FnOnce(&mut Self)) {
        if self.editable() {
            edit(self);
            self.clear_confirmation();
            self.sections = sections(&self.settings);
        } else {
            self.sync_text_inputs();
        }
    }

    fn step_code_font_size(&mut self, delta: i16) {
        self.mutate(|settings| step_size(&mut settings.editor_font, delta));
    }

    fn step_interface_scale(&mut self, delta: i16) {
        let step = if delta < 0 {
            ScaleStep::Smaller
        } else {
            ScaleStep::Bigger
        };
        self.mutate(|settings| {
            let scale = &mut settings.theme_tuning.interface_scale;
            *scale = scale.stepped(step);
        });
    }

    fn step_terminal_font_size(&mut self, delta: i16) {
        self.mutate(|settings| step_size(&mut settings.terminal_font, delta));
    }

    fn update_quiet_start(&mut self) {
        self.edit_text(|model| {
            if let Ok(parsed) = model.quiet_start.text.trim().parse::<TimeOfDay>() {
                model.settings.attention.quiet_hours.start = parsed;
            }
        });
    }

    fn update_quiet_end(&mut self) {
        self.edit_text(|model| {
            if let Ok(parsed) = model.quiet_end.text.trim().parse::<TimeOfDay>() {
                model.settings.attention.quiet_hours.end = parsed;
            }
        });
    }

    pub(crate) fn look_at(&mut self, remote: Option<(EnvironmentName, Host)>) {
        if self.remote != remote {
            self.remote = remote;
            self.checking_health = self.any_checking();
            self.pending.retain(|action| {
                !matches!(
                    action,
                    Action::ListModels(..) | Action::AcpAuthStatus { .. }
                )
            });
            self.defaults.asked.clear();
            *self.accounts = accounts::Accounts::default();
            self.ask_host();
        }
    }

    fn host(&self) -> &Host {
        self.remote.as_ref().map_or(&Host::Local, |(_, host)| host)
    }

    fn ask_host(&mut self) {
        if self.current_section() == Some(HARNESSES) {
            self.request_models();
            self.request_acp_auth();
        }
    }

    fn spot(&self) -> HarnessSpot {
        HarnessSpot {
            environment: self.remote.as_ref().map(|(name, _)| name.clone()),
            root: None,
        }
    }

    fn is_shown(&self, place: &HealthPlace) -> bool {
        match (&self.remote, place) {
            (Some((_, shown)), HealthPlace::Ssh { host }) => shown == host,
            (None, HealthPlace::ThisComputer | HealthPlace::Wsl { .. }) => true,
            _ => false,
        }
    }

    fn request_health_check(&mut self) {
        if !self.checking_health && self.queue(Action::CheckHealth(self.spot())) {
            self.checking_health = true;
        }
    }

    fn request_gateway_check(&mut self) {
        if self.gateway == GatewayState::Checking {
            return;
        }
        if self.queue(Action::CheckGateway(self.saved.gateway.url.clone())) {
            self.gateway = GatewayState::Checking;
        }
    }

    fn request_install_integration(&mut self) {
        if matches!(
            self.integration,
            IntegrationView::Checking | IntegrationView::Installing
        ) {
            return;
        }
        if self.queue(Action::InstallIntegration) {
            self.integration = IntegrationView::Installing;
        }
    }

    pub(super) fn active_section(&self, indices: &[usize]) -> Option<usize> {
        if indices.contains(&self.selected) {
            Some(self.selected)
        } else {
            indices.first().copied()
        }
    }

    fn current_section(&self) -> Option<usize> {
        if self.query.text.trim().is_empty() {
            return Some(self.selected);
        }
        self.active_section(&visible(self))
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.section_changed();
    }

    pub(crate) fn show(&mut self, page: SettingsPage) {
        self.query = TextEdit::new("");
        match page {
            SettingsPage::Gateway => self.select(GATEWAY),
            SettingsPage::Skills => self.select(SKILLS),
            SettingsPage::Connect => self.select(KRAD_CONNECT),
            SettingsPage::CloudRunners => self.select(CLOUD_RUNNERS),
            SettingsPage::McpServers { is_adding } => {
                self.select(MCP_SERVERS);
                if is_adding {
                    self.open_server_form();
                }
            }
        }
    }

    fn section_changed(&mut self) {
        self.defaults.chooser = None;
        self.icons = icons::Picker::Closed;
        let active = self.current_section();
        self.extensions = extensions::Browser::default();
        self.mcp.close_form();
        self.runners.close_form();
        if active == Some(SKILLS) {
            self.reload_library();
        }
        if active == Some(HARNESSES) {
            self.request_integration_status();
            self.request_models();
            self.request_acp_auth();
        } else {
            self.accounts.close();
        }
    }

    fn health_for(&self, preset: AgentPreset) -> Option<&HarnessCheck> {
        self.health
            .iter()
            .find(|item| {
                item.harness == preset
                    && self.remote.is_none()
                    && item.place == HealthPlace::ThisComputer
            })
            .or_else(|| {
                self.health
                    .iter()
                    .find(|item| item.harness == preset && self.is_shown(&item.place))
            })
            .map(|item| &item.check)
    }
}

fn step_size(font: &mut krad_domain::FontChoice, delta: i16) {
    let current = i16::from(font.size.map_or(DEFAULT_CODE_FONT_SIZE, FontSize::points));
    let clamped = (current + delta).clamp(i16::from(FontSize::MIN), i16::from(FontSize::MAX));
    font.size = Some(FontSize::new(
        u8::try_from(clamped).unwrap_or(DEFAULT_CODE_FONT_SIZE),
    ));
}

pub(crate) fn load() -> Result<Model, String> {
    let dir = krad_store::config_dir().ok_or("No Krad configuration directory")?;
    let settings = match std::fs::read(krad_store::settings_file_in(&dir)) {
        Ok(bytes) => serde_json::from_slice::<Settings>(&bytes)
            .map_err(|_| "Could not parse saved settings")?,
        Err(error) if error.kind() == ErrorKind::NotFound => Settings::default(),
        Err(_) => return Err("Could not read saved settings".into()),
    };
    Ok(Model::from_settings(settings))
}

fn edit_settings(s: &mut State, f: impl FnOnce(&mut Model)) {
    if let Some(model) = s.home.settings_mut() {
        f(model);
    }
}

fn card() -> El {
    col().px(21.).py(1.).border(1., hair()).radius(10.)
}

fn divider() -> El {
    el().h(1.).fill(hair())
}

fn heading_block(title: &'static str, subtitle: &str) -> El {
    col()
        .child(label(title, 16., WHITE).font(font(16., 600.)))
        .child(label(subtitle, 14., SUB).mt(4.).mb(20.).wrap())
}

fn setting_row(title: &'static str, detail: &'static str, control: El) -> El {
    strip(24.)
        .min_h(74.)
        .py(16.)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(2.)
                .child(label(title, 14., WHITE).wrap())
                .child(label(detail, 13., SUB).wrap()),
        )
        .child(control)
}

fn dropdown(key: &'static str, value: &str, on_press: impl Fn(&mut State) + 'static) -> El {
    strip(8.)
        .h(32.)
        .px(10.)
        .radius(6.)
        .key(key)
        .label(value)
        .role("button")
        .focusable(true)
        .hover_fill(crate::ui::theme::overlay(HOVER))
        .on_press(on_press)
        .child(label(value, 14., WHITE))
        .child(icon(crate::ui::glyphs::Glyph::ChevronDown.or(&CHEVRON), 12.).color(c(MUTED)))
}
