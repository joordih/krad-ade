use super::{
    accounts::Accounts,
    adapter::{Integration, Update},
    edit_settings, Action, Model, SaveStatus, HARNESSES,
};
use crate::{
    ui::widgets::{button, dot, BAD, GOOD, MUTED, SUB},
    ui::widgets::{label, strip, WHITE},
};
use krad_domain::Settings;
use krad_protocol::HarnessCheck;
use rune::{col, el, El};

const READ_ONLY_HINT: &str = "Close Krad and reload with Command-R to edit settings.";
const CONNECTING: &str = "Connecting to the runtime…";
const UNSAVED: &str = "Unsaved changes";
const APPLY_SAVES: &str = "Nothing is written until you apply them to settings.json.";
const APPLYING: &str = "Applying…";
const SAVED: &str = "Saved";
const SAVED_DETAIL: &str = "The runtime wrote these settings to settings.json.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Access {
    #[default]
    Connecting,
    Live,
    ReadOnly(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum IntegrationView {
    #[default]
    Unknown,
    Checking,
    Installing,
    Known(Integration),
}

impl Model {
    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.pending.pop_front()
    }

    pub(crate) fn apply(&mut self, update: Update) {
        match update {
            Update::Loaded(loaded) => {
                self.access = Access::Live;
                self.problem = None;
                self.health = loaded.health;
                self.checking_health = self.any_checking();
                self.gateway = loaded.gateway;
                self.runners.load(loaded.runners);
                self.defaults.listed = loaded
                    .models
                    .into_iter()
                    .map(|listed| ((listed.host, listed.harness), listed.models))
                    .collect();
                self.defaults.asked.clear();
                self.defaults.agents = loaded.agents.into_iter().collect();
                self.adopt(loaded.settings, false);
                if self.current_section() == Some(HARNESSES) {
                    self.request_integration_status();
                    self.ask_host();
                }
            }
            Update::Changed(settings) => {
                if *settings != self.saved {
                    self.clear_confirmation();
                }
                self.adopt(*settings, false);
            }
            Update::Saved(settings) => {
                let sent = self.submitted.take();
                self.uncommitted = None;
                self.save_status = if sent.is_some() {
                    SaveStatus::Confirmed
                } else {
                    SaveStatus::Idle
                };
                self.mcp.forget_orphans(&self.saved.mcp, &settings.mcp);
                if sent.is_some() {
                    for command in super::runners::saved_changes(&self.saved.cloud, &settings.cloud)
                    {
                        self.queue(Action::Runner(command));
                    }
                }
                self.installer.saved(&settings.extensions);
                let follow =
                    !self.windows.invalid() && sent.is_some_and(|sent| *sent == self.settings);
                self.adopt(*settings, follow);
            }
            Update::NotSaved(error) => {
                self.save_status = SaveStatus::Failed;
                self.uncommitted = None;
                self.fail(error);
            }
            Update::Refused(error) => self.fail(error),
            Update::Health(checked) => {
                match self
                    .health
                    .iter_mut()
                    .find(|item| item.place == checked.place && item.harness == checked.harness)
                {
                    Some(item) => *item = checked,
                    None => self.health.push(checked),
                }
                self.checking_health = self.any_checking();
            }
            Update::Connect(update) => self.connect.apply(update),
            Update::Runner(shown) => self.runners.state_changed(shown),
            Update::RunnerLogins(logins) => self.runners.logins_changed(logins),
            Update::RunnerGone(runner) => self.runners.forget(runner),
            Update::Gateway(state) => self.gateway = state,
            Update::Integration(state) => self.integration = IntegrationView::Known(state),
            Update::Models(listed) => self.listed(listed),
            Update::Agents(host, agents) => self.agents_found(host, agents),
            Update::AcpAuth(shown) => self.acp_auth_heard(shown),
            Update::AcpAuthAnswered(spot, agent, listing) => {
                self.acp_auth_answered(&spot, agent, listing);
            }
            Update::AcpLogoutFailed(spot, agent, error) => {
                self.acp_logout_failed(&spot, agent, error);
            }
        }
    }

    pub(crate) fn set_read_only(&mut self, reason: impl Into<String>) {
        self.save_status = SaveStatus::Idle;
        self.access = Access::ReadOnly(reason.into());
        self.pending.clear();
        self.submitted = None;
        self.roll_back();
        self.checking_health = false;
        *self.connect = super::connect::Phones::default();
        self.integration = IntegrationView::Unknown;
        *self.accounts = Accounts::default();
        self.defaults.chooser = None;
        self.icons = super::icons::Picker::Closed;
        self.defaults.asked.clear();
        self.clear_confirmation();
        self.discard();
    }

    pub(crate) fn reconnect(&mut self) {
        self.access = Access::Connecting;
        self.problem = None;
        self.clear_confirmation();
        self.defaults.asked.clear();
        *self.accounts = Accounts::default();
        self.roll_back();
        self.pending.clear();
        self.pending.push_back(Action::Subscribe);
    }

    pub(super) fn live(&self) -> bool {
        self.access == Access::Live
    }

    pub(super) fn dirty(&self) -> bool {
        self.settings != self.saved || self.windows.invalid()
    }

    pub(super) fn queue(&mut self, action: Action) -> bool {
        if !self.live() {
            return false;
        }
        self.pending.push_back(action);
        true
    }

    pub(crate) fn can_apply_shortcut(&self) -> bool {
        self.editable() && !self.dirty() && self.save_status != SaveStatus::Failed
    }

    pub(crate) fn quiet_hours_blocked(&self) -> Option<&'static str> {
        match self.access {
            Access::Connecting => Some("Loading notification settings…"),
            Access::ReadOnly(_) => Some("Notification settings are read only."),
            Access::Live if self.submitted.is_some() => Some("Saving settings…"),
            Access::Live if self.save_status == SaveStatus::Failed => {
                Some("Save failed. Retry in Settings.")
            }
            Access::Live if !self.can_apply_shortcut() => {
                Some("Apply or discard your changes in Settings first.")
            }
            Access::Live => None,
        }
    }

    pub(crate) fn apply_quiet_hours_shortcut(&mut self) {
        if self.can_apply_shortcut() {
            self.toggle_quiet_hours();
            self.request_apply();
        }
    }

    pub(crate) fn toggle_minimap(&mut self) {
        if self.can_apply_shortcut() {
            self.mutate(|settings| settings.editor.minimap = settings.editor.minimap.toggled());
            self.request_apply();
        }
    }

    pub(super) fn request_apply(&mut self) {
        if self.windows.invalid()
            || self.save_status == SaveStatus::Conflict
            || (!self.dirty() && self.save_status != SaveStatus::Failed)
            || self.submitted.is_some()
        {
            return;
        }
        let draft = Box::new(self.settings.clone());
        if self.queue(Action::Save(draft.clone())) {
            self.problem = None;
            self.submitted = Some(draft);
        }
    }

    pub(super) fn can_commit(&self) -> bool {
        self.editable() && self.save_status != SaveStatus::Conflict
    }

    pub(super) fn commit(&mut self, edit: impl Fn(&mut Settings)) {
        if !self.can_commit() {
            return;
        }
        let before = Box::new(self.saved.clone());
        edit(&mut self.saved);
        edit(&mut self.settings);
        let sent = Box::new(self.saved.clone());
        if self.queue(Action::Save(sent.clone())) {
            self.problem = None;
            self.submitted = Some(sent);
            self.uncommitted = Some(before);
        }
        self.clear_confirmation();
        self.refresh();
    }

    fn roll_back(&mut self) {
        if let Some(before) = self.uncommitted.take() {
            self.saved = *before;
        }
    }

    pub(super) fn discard(&mut self) {
        self.extensions = super::extensions::Browser::default();
        if self.submitted.is_some() {
            return;
        }
        self.installer.keep_all();
        self.windows = super::windows::Windows::default();
        self.mcp.forget_orphans(&self.settings.mcp, &self.saved.mcp);
        self.settings = self.saved.clone();
        if self.save_status == SaveStatus::Conflict {
            self.save_status = SaveStatus::Idle;
        }
        self.refresh();
    }

    pub(super) fn request_integration_status(&mut self) {
        if self.integration == IntegrationView::Unknown && self.queue(Action::IntegrationStatus) {
            self.integration = IntegrationView::Checking;
        }
    }

    pub(super) fn any_checking(&self) -> bool {
        self.health
            .iter()
            .any(|item| item.check == HarnessCheck::Checking && self.is_shown(&item.place))
    }

    fn adopt(&mut self, settings: Settings, follow: bool) {
        let clean = follow || !self.dirty();
        if clean {
            if self.settings.gateway != settings.gateway || follow {
                self.windows = super::windows::Windows::default();
            }
            self.settings = settings.clone();
        } else {
            if self.settings.appearance == self.saved.appearance {
                self.settings.appearance = settings.appearance;
                self.saved.appearance = settings.appearance;
            }
            let scale = settings.theme_tuning.interface_scale;
            if self.settings.theme_tuning.interface_scale == self.saved.theme_tuning.interface_scale
            {
                self.settings.theme_tuning.interface_scale = scale;
                self.saved.theme_tuning.interface_scale = scale;
            }
            if self.saved != settings
                && self.settings != settings
                && self.submitted.as_deref() != Some(&settings)
            {
                self.save_status = SaveStatus::Conflict;
            }
        }
        self.saved = settings;
        if !self.dirty() && self.save_status == SaveStatus::Conflict {
            self.save_status = SaveStatus::Idle;
        }
        self.refresh();
    }

    fn fail(&mut self, error: String) {
        self.problem = Some(error);
        self.submitted = None;
        self.roll_back();
        self.clear_confirmation();
        self.defaults.asked.clear();
        self.checking_health = false;
        if matches!(
            self.integration,
            IntegrationView::Checking | IntegrationView::Installing
        ) {
            self.integration = IntegrationView::Unknown;
        }
    }
}

fn message(title: &str, detail: &str, color: u32) -> El {
    col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(label(title, 14., color).wrap())
        .child(label(detail, 13., SUB).wrap())
}

fn apply_button(name: &'static str, applying: bool) -> El {
    button(if applying { APPLYING } else { name }, true)
        .h(30.)
        .key("settings-apply")
        .label(name)
        .role("button")
        .focusable(!applying)
        .on_press(|s: &mut crate::State| edit_settings(s, Model::request_apply))
}

pub(super) fn status_bar(m: &Model) -> El {
    let bar = strip(12.).key("settings-status").mb(20.);
    let bar = match &m.access {
        Access::Connecting => bar.child(message(CONNECTING, "", MUTED)),
        Access::ReadOnly(reason) => bar.child(message(reason, READ_ONLY_HINT, MUTED)),
        Access::Live if m.dirty() => {
            let applying = m.submitted.is_some();
            let notice = if m.save_status == SaveStatus::Conflict {
                message(
                    "Settings changed elsewhere",
                    "Discard this draft to load the latest settings.",
                    BAD,
                )
            } else if m.windows.invalid() {
                message(
                    "Invalid context window",
                    "Check the token limits in Gateway.",
                    BAD,
                )
            } else {
                message(UNSAVED, APPLY_SAVES, WHITE)
            };
            bar.child(notice)
                .child(
                    button("Discard", false)
                        .h(30.)
                        .key("settings-discard")
                        .label("Discard")
                        .role("button")
                        .focusable(!applying)
                        .on_press(|s: &mut crate::State| edit_settings(s, Model::discard)),
                )
                .children(
                    (m.save_status != SaveStatus::Conflict && !m.windows.invalid())
                        .then(|| apply_button("Apply", applying)),
                )
        }
        Access::Live if m.save_status == SaveStatus::Failed => bar
            .child(message(
                "Settings active for this session",
                "Retry to save them for next time.",
                WHITE,
            ))
            .child(apply_button("Retry", m.submitted.is_some())),
        Access::Live if m.save_status == SaveStatus::Confirmed && m.problem.is_none() => bar
            .child(dot(GOOD))
            .child(message(SAVED, SAVED_DETAIL, WHITE)),
        Access::Live => return problem_line(m).unwrap_or_else(el),
    };
    match problem_line(m) {
        Some(problem) => col().child(bar).child(problem),
        None => bar,
    }
}

fn problem_line(m: &Model) -> Option<El> {
    m.problem.as_deref().map(|problem| {
        label(problem, 13., BAD)
            .key("settings-problem")
            .mb(16.)
            .wrap()
    })
}

#[cfg(test)]
mod tests {
    use super::{super::adapter::Loaded, *};
    use krad_domain::{AgentPreset, AppearanceMode, HarnessHealth};
    use krad_protocol::{GatewayState, HarnessChecked, HarnessSpot, HealthPlace};

    fn live(settings: Settings) -> Model {
        let mut model = Model::from_settings(Settings::default());
        assert_eq!(model.take_action(), Some(Action::Subscribe));
        model.apply(Update::Loaded(Box::new(Loaded {
            runners: krad_protocol::RunnersSnapshot::default(),
            settings,
            health: Vec::new(),
            gateway: GatewayState::Unset,
            models: Vec::new(),
            agents: Vec::new(),
        })));
        model
    }

    #[test]
    fn appearance_events_follow_unedited_fields_and_preserve_pending_edits() {
        let initial = Settings {
            appearance: AppearanceMode::System,
            ..Settings::default()
        };
        let mut model = live(initial.clone());
        model.settings.interface_font.family = Some("Draft".into());
        let mut changed = initial.clone();
        changed.appearance = AppearanceMode::Dark;
        model.apply(Update::Changed(Box::new(changed)));
        assert_eq!(model.settings.appearance, AppearanceMode::Dark);
        assert_eq!(
            model.settings.interface_font.family.as_deref(),
            Some("Draft")
        );
        assert!(model.dirty());
        assert_eq!(model.take_action(), None);
        model.settings.appearance = AppearanceMode::Light;
        model.apply(Update::Changed(Box::new(initial)));
        assert_eq!(model.settings.appearance, AppearanceMode::Light);
    }

    #[test]
    fn a_new_interface_scale_reaches_a_draft_without_a_conflict() {
        let initial = Settings::default();
        let mut model = live(initial.clone());
        model.settings.interface_font.family = Some("Draft".into());
        let mut changed = initial.clone();
        changed.theme_tuning.interface_scale = initial
            .theme_tuning
            .interface_scale
            .stepped(krad_domain::ScaleStep::Bigger);
        let scale = changed.theme_tuning.interface_scale;
        model.apply(Update::Changed(Box::new(changed)));
        assert_eq!(model.settings.theme_tuning.interface_scale, scale);
        assert!(model.save_status != SaveStatus::Conflict);
        assert!(model.dirty());
    }

    fn dark(settings: &mut Settings) {
        settings.appearance = AppearanceMode::Dark;
    }

    #[test]
    fn edits_stay_a_draft_until_applied_and_follow_the_runtime_answer() -> Result<(), &'static str>
    {
        let mut model = live(Settings::default());
        model.mutate(dark);
        assert!(model.dirty());
        assert_eq!(model.take_action(), None);
        model.request_apply();
        let Some(Action::Save(sent)) = model.take_action() else {
            return Err("an explicit apply queues one save");
        };
        model.request_apply();
        assert_eq!(model.take_action(), None);
        let mut merged = (*sent).clone();
        merged.performance_mode = krad_domain::PerformanceMode::On;
        model.apply(Update::Saved(Box::new(merged.clone())));
        assert_eq!(model.settings, merged);
        assert!(!model.dirty());
        Ok(())
    }

    #[test]
    fn discard_restores_the_runtime_settings_and_remote_changes_keep_the_draft() {
        let mut model = live(Settings::default());
        model.mutate(dark);
        let remote = Settings {
            window_material: krad_domain::WindowMaterial::Opaque,
            ..Settings::default()
        };
        model.apply(Update::Changed(Box::new(remote.clone())));
        assert_eq!(model.settings.appearance, AppearanceMode::Dark);
        assert_eq!(model.saved, remote);
        model.request_apply();
        assert!(model.take_action().is_none());
        assert!(model.save_status == SaveStatus::Conflict);
        model.discard();
        assert!(model.save_status != SaveStatus::Conflict);
        assert_eq!(model.settings, remote);
        model.apply(Update::Changed(Box::default()));
        assert_eq!(model.settings, Settings::default());
    }

    #[test]
    fn failed_write_can_be_retried_after_the_runtime_echoes_the_draft() -> Result<(), &'static str>
    {
        let mut model = live(Settings::default());
        model.mutate(dark);
        model.request_apply();
        let Some(Action::Save(sent)) = model.take_action() else {
            return Err("missing initial save");
        };
        model.apply(Update::NotSaved("denied".into()));
        model.apply(Update::Changed(sent.clone()));
        assert!(!model.dirty());
        assert!(model.save_status != SaveStatus::Confirmed);
        assert_eq!(model.take_action(), None);
        model.request_apply();
        model.request_apply();
        assert_eq!(model.take_action(), Some(Action::Save(sent.clone())));
        assert_eq!(model.take_action(), None);
        model.apply(Update::Saved(sent));
        assert!(model.save_status == SaveStatus::Confirmed);
        assert!(model.problem.is_none());
        model.request_apply();
        assert_eq!(model.take_action(), None);
        Ok(())
    }

    #[test]
    fn inbox_shortcut_preserves_settings_drafts_and_waits_for_confirmation() {
        let mut model = live(Settings::default());
        model.mutate(dark);
        let draft = model.settings.clone();
        assert!(model.quiet_hours_blocked().is_some());
        model.apply_quiet_hours_shortcut();
        assert_eq!(model.settings, draft);
        assert_eq!(model.take_action(), None);
        model.discard();
        assert!(model.quiet_hours_blocked().is_none());
        model.apply_quiet_hours_shortcut();
        assert!(model.quiet_hours_blocked().is_some());
        model.apply_quiet_hours_shortcut();
        assert!(matches!(model.take_action(), Some(Action::Save(_))));
        assert_eq!(model.take_action(), None);
        model.apply(Update::NotSaved("Write failed".into()));
        assert!(model.quiet_hours_blocked().is_some());
        model.apply_quiet_hours_shortcut();
        assert_eq!(model.take_action(), None);
        model.set_read_only("offline");
        assert!(model.quiet_hours_blocked().is_some());
        model.apply_quiet_hours_shortcut();
        assert_eq!(model.take_action(), None);
    }

    #[test]
    fn quiet_hours_toggle_changes_only_the_draft_and_a_failed_write_is_shown() {
        let mut model = live(Settings::default());
        model.toggle_quiet_hours();
        assert!(model.dirty());
        assert_eq!(model.take_action(), None);
        model.request_apply();
        assert!(matches!(model.take_action(), Some(Action::Save(_))));
        model.toggle_quiet_hours();
        assert!(model.settings.attention.quiet_hours.switch.is_on());
        model.apply(Update::NotSaved(
            "Could not write settings.json: denied".into(),
        ));
        assert!(model.submitted.is_none());
        assert!(model.dirty());
        assert_eq!(
            model.problem.as_deref(),
            Some("Could not write settings.json: denied")
        );
        model.set_read_only("Profile in use · Read only");
        model.toggle_quiet_hours();
        assert!(!model.dirty());
    }

    #[test]
    fn read_only_profiles_refuse_edits_and_actions_until_reconnected() {
        let mut model = Model::from_settings(Settings::default());
        model.set_read_only("Profile in use · Read only");
        model.mutate(dark);
        model.request_apply();
        model.request_health_check();
        model.request_gateway_check();
        model.request_install_integration();
        assert_eq!(model.settings, Settings::default());
        assert_eq!(model.take_action(), None);
        model.reconnect();
        assert_eq!(model.take_action(), Some(Action::Subscribe));
        assert_eq!(model.access, Access::Connecting);
        model.mutate(dark);
        assert!(!model.dirty());
    }

    #[test]
    fn going_read_only_drops_the_draft_and_pending_requests() {
        let mut model = live(Settings::default());
        model.mutate(dark);
        model.request_apply();
        model.set_read_only("Runtime disconnected · Read only");
        assert_eq!(model.take_action(), None);
        assert!(!model.dirty());
        assert!(model.submitted.is_none());
    }

    #[test]
    fn failures_surface_and_clear_transient_states() {
        let mut model = live(Settings::default());
        model.request_health_check();
        assert_eq!(
            model.take_action(),
            Some(Action::CheckHealth(HarnessSpot::default()))
        );
        model.apply(Update::Health(HarnessChecked {
            place: HealthPlace::ThisComputer,
            harness: AgentPreset::Codex,
            check: HarnessCheck::Checking,
        }));
        assert!(model.checking_health);
        model.apply(Update::Health(HarnessChecked {
            place: HealthPlace::ThisComputer,
            harness: AgentPreset::Codex,
            check: HarnessCheck::Done(HarnessHealth::Missing),
        }));
        assert!(!model.checking_health);
        assert_eq!(model.health.len(), 1);
        model.selected = HARNESSES;
        model.request_integration_status();
        assert_eq!(model.take_action(), Some(Action::IntegrationStatus));
        model.apply(Update::Refused("No CLI".to_owned()));
        assert_eq!(model.problem.as_deref(), Some("No CLI"));
        assert_eq!(model.integration, IntegrationView::Unknown);
    }
}
