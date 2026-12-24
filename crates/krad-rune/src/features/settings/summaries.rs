mod sections;
use krad_domain::{
    ApiDiscoveryFile, AppUpdateCheck, AppearanceMode, AttentionSound, CodeTools, ComposerDesign,
    ExtensionTools, FontChoice, GitlabSignIn, JavaEngine, Minimap, ModelPickerLayout, OfferedTwin,
    PerformanceMode, ProblemLens, Settings, Switch, ToolchainActivation, WebhookSigning,
    WindowMaterial,
};
pub(super) use sections::sections;

#[derive(Clone, Copy)]
pub(super) enum Control {
    ReadOnly,
    Toggle { on: bool, action: fn(&mut Settings) },
    Cycle { action: fn(&mut Settings) },
    DefaultHarness,
    GatewayCheck,
}

pub(super) struct Row {
    pub(super) title: &'static str,
    pub(super) detail: &'static str,
    pub(super) value: String,
    pub(super) control: Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Category {
    App,
    Agents,
    Development,
    Integrations,
    System,
}

impl Category {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::App => "App",
            Self::Agents => "Agents",
            Self::Development => "Development",
            Self::Integrations => "Integrations",
            Self::System => "System",
        }
    }
}

pub(super) struct Section {
    pub(super) name: &'static str,
    pub(super) category: Category,
    pub(super) subtitle: &'static str,
    pub(super) rows: Vec<Row>,
}

fn on(value: bool) -> String {
    if value { "On" } else { "Off" }.into()
}

fn read_only(title: &'static str, detail: &'static str, value: impl Into<String>) -> Row {
    Row {
        title,
        detail,
        value: value.into(),
        control: Control::ReadOnly,
    }
}

fn toggle(
    title: &'static str,
    detail: &'static str,
    is_on: bool,
    action: fn(&mut Settings),
) -> Row {
    Row {
        title,
        detail,
        value: on(is_on),
        control: Control::Toggle { on: is_on, action },
    }
}

fn cycle(
    title: &'static str,
    detail: &'static str,
    value: impl Into<String>,
    action: fn(&mut Settings),
) -> Row {
    Row {
        title,
        detail,
        value: value.into(),
        control: Control::Cycle { action },
    }
}

fn font_value(choice: &FontChoice) -> String {
    let name = choice.family_or("Default");
    choice.size.map_or_else(
        || name.to_owned(),
        |size| format!("{name} · {} pt", size.points()),
    )
}

pub(super) const fn appearance_label(mode: AppearanceMode) -> &'static str {
    match mode {
        AppearanceMode::System => "System",
        AppearanceMode::Dark => "Dark",
        AppearanceMode::Light => "Light",
    }
}

pub(super) const fn next_appearance(mode: AppearanceMode) -> AppearanceMode {
    match mode {
        AppearanceMode::System => AppearanceMode::Dark,
        AppearanceMode::Dark => AppearanceMode::Light,
        AppearanceMode::Light => AppearanceMode::System,
    }
}

pub(super) const fn material_label(material: WindowMaterial) -> &'static str {
    match material {
        WindowMaterial::Glass => "Translucent",
        WindowMaterial::Blurred => "Blurred",
        WindowMaterial::Mica => "Mica",
        WindowMaterial::Opaque => "Opaque",
    }
}

pub(super) const fn next_material(material: WindowMaterial) -> WindowMaterial {
    match material {
        WindowMaterial::Glass => WindowMaterial::Blurred,
        WindowMaterial::Blurred => WindowMaterial::Mica,
        WindowMaterial::Mica => WindowMaterial::Opaque,
        WindowMaterial::Opaque => WindowMaterial::Glass,
    }
}

pub(super) const fn sound_label(sound: AttentionSound) -> &'static str {
    match sound {
        AttentionSound::Pop => "Soft knock",
        AttentionSound::Chime => "Chime",
        AttentionSound::Ping => "Ping",
        AttentionSound::Bell => "Bell",
        AttentionSound::Silent => "None",
    }
}

pub(super) const fn next_sound(sound: AttentionSound) -> AttentionSound {
    match sound {
        AttentionSound::Pop => AttentionSound::Chime,
        AttentionSound::Chime => AttentionSound::Ping,
        AttentionSound::Ping => AttentionSound::Bell,
        AttentionSound::Bell => AttentionSound::Silent,
        AttentionSound::Silent => AttentionSound::Pop,
    }
}

pub(super) fn permissions_label(settings: &Settings) -> &'static str {
    let rule = settings.attention.rules.permissions;
    match (rule.notify, rule.sound) {
        (Switch::Off, _) => "Off",
        (Switch::On, AttentionSound::Silent) => "Notification",
        (Switch::On, _) => "Notification and sound",
    }
}

pub(super) fn cycle_permissions(settings: &mut Settings) {
    let rule = settings.attention.rules.permissions;
    match (rule.notify, rule.sound) {
        (Switch::Off, _) => {
            settings.attention.notifications = Switch::On;
            settings.attention.rules.permissions.notify = Switch::On;
            settings.attention.rules.permissions.sound = AttentionSound::Silent;
            settings.attention.rules.asks.notify = Switch::On;
            settings.attention.rules.asks.sound = AttentionSound::Silent;
        }
        (Switch::On, AttentionSound::Silent) => {
            settings.attention.notifications = Switch::On;
            settings.attention.rules.permissions.notify = Switch::On;
            settings.attention.rules.permissions.sound = AttentionSound::Pop;
            settings.attention.rules.asks.notify = Switch::On;
            settings.attention.rules.asks.sound = AttentionSound::Pop;
        }
        (Switch::On, _) => {
            settings.attention.rules.permissions.notify = Switch::Off;
            settings.attention.rules.permissions.sound = AttentionSound::Silent;
            settings.attention.rules.asks.notify = Switch::Off;
            settings.attention.rules.asks.sound = AttentionSound::Silent;
        }
    }
}

pub(super) fn finished_label(settings: &Settings) -> &'static str {
    let rule = settings.attention.rules.finished;
    match (rule.notify, rule.sound) {
        (Switch::Off, _) => "Off",
        (Switch::On, AttentionSound::Silent) => "Notification",
        (Switch::On, _) => "Notification and sound",
    }
}

pub(super) fn cycle_finished(settings: &mut Settings) {
    let rule = settings.attention.rules.finished;
    match (rule.notify, rule.sound) {
        (Switch::Off, _) => {
            settings.attention.notifications = Switch::On;
            settings.attention.rules.finished.notify = Switch::On;
            settings.attention.rules.finished.sound = AttentionSound::Silent;
        }
        (Switch::On, AttentionSound::Silent) => {
            let sound = if settings.attention.rules.permissions.sound == AttentionSound::Silent {
                AttentionSound::Pop
            } else {
                settings.attention.rules.permissions.sound
            };
            settings.attention.notifications = Switch::On;
            settings.attention.rules.finished.notify = Switch::On;
            settings.attention.rules.finished.sound = sound;
        }
        (Switch::On, _) => {
            settings.attention.rules.finished.notify = Switch::Off;
            settings.attention.rules.finished.sound = AttentionSound::Silent;
        }
    }
}

fn toggle_updates(s: &mut Settings) {
    s.app_updates = match s.app_updates {
        AppUpdateCheck::Automatic => AppUpdateCheck::Manual,
        AppUpdateCheck::Manual => AppUpdateCheck::Automatic,
    };
}

fn toggle_performance(s: &mut Settings) {
    s.performance_mode = match s.performance_mode {
        PerformanceMode::Off => PerformanceMode::On,
        PerformanceMode::On => PerformanceMode::Off,
    };
}

fn cycle_offered_twin(s: &mut Settings) {
    s.offered_twin = s.offered_twin.flipped();
}

fn toggle_code_tools(s: &mut Settings) {
    s.code_tools = match s.code_tools {
        CodeTools::On => CodeTools::Off,
        CodeTools::Off => CodeTools::On,
    };
}

fn cycle_java_engine(s: &mut Settings) {
    s.java_engine = match s.java_engine {
        JavaEngine::Jdtls => JavaEngine::IntelliJ,
        JavaEngine::IntelliJ => JavaEngine::Jdtls,
    };
}

fn cycle_problem_lens(s: &mut Settings) {
    s.editor.problem_lens = match s.editor.problem_lens {
        ProblemLens::Off => ProblemLens::Errors,
        ProblemLens::Errors => ProblemLens::ErrorsAndWarnings,
        ProblemLens::ErrorsAndWarnings => ProblemLens::All,
        ProblemLens::All => ProblemLens::Off,
    };
}

pub(super) fn toggle_usage(settings: &mut Settings) {
    use krad_domain::UsageIndicator::{Hidden, Shown};
    settings.plan_usage.indicator = match settings.plan_usage.indicator {
        Shown => Hidden,
        Hidden => Shown,
    };
}

fn toggle_minimap(s: &mut Settings) {
    s.editor.minimap = s.editor.minimap.toggled();
}

fn toggle_toolchain_activation(s: &mut Settings) {
    s.toolchain_activation = match s.toolchain_activation {
        ToolchainActivation::Off => ToolchainActivation::On,
        ToolchainActivation::On => ToolchainActivation::Off,
    };
}

fn toggle_extension_tools(s: &mut Settings) {
    s.extension_tools = match s.extension_tools {
        ExtensionTools::On => ExtensionTools::Off,
        ExtensionTools::Off => ExtensionTools::On,
    };
}

fn cycle_gitlab_sign_in(s: &mut Settings) {
    s.gitlab.sign_in = match s.gitlab.sign_in {
        GitlabSignIn::Browser => GitlabSignIn::DeviceCode,
        GitlabSignIn::DeviceCode => GitlabSignIn::Browser,
    };
}

fn toggle_api_discovery(s: &mut Settings) {
    s.api_discovery_file = match s.api_discovery_file {
        ApiDiscoveryFile::On => ApiDiscoveryFile::Off,
        ApiDiscoveryFile::Off => ApiDiscoveryFile::On,
    };
}

const MAX_CLOUD_SESSIONS: u8 = 16;

fn cycle_cloud_sessions(s: &mut Settings) {
    s.cloud.max_sessions = s.cloud.max_sessions % MAX_CLOUD_SESSIONS + 1;
}

fn cycle_composer(s: &mut Settings) {
    s.beta.composer = match s.beta.composer {
        ComposerDesign::Classic => ComposerDesign::Tray,
        ComposerDesign::Tray => ComposerDesign::Classic,
    };
}

fn cycle_model_picker(s: &mut Settings) {
    s.beta.model_picker = match s.beta.model_picker {
        ModelPickerLayout::Side => ModelPickerLayout::Stacked,
        ModelPickerLayout::Stacked => ModelPickerLayout::Side,
    };
}
