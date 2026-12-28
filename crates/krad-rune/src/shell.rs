mod dialogs;
use crate::features::arcade;
use dialogs::{
    activation, archive, close_terminal, close_workspace, cloud, question, remove_project, rename,
    sign_in, team, templates, toolchain, workspace,
};

mod ssh;
pub(crate) mod voice;
pub(crate) use arcade::Model as Arcade;
mod browser;
mod chat_edits;
mod closed_chats;
mod content;
mod creation;
mod editor;
mod editor_chat;
mod editor_terminals;
mod extensions;
mod header;
mod inbox;
mod sidebar;
mod variants;
pub(crate) use content::view;
pub(crate) use header::{OpenTab, TabItem};
pub(crate) use workspace::FolderAction;
#[cfg(test)]
#[path = "../tests/flows/shell/suite.rs"]
mod tests;

pub(crate) mod commands;
mod input;
mod live_sessions;
mod navigation;
mod panes;
mod poll;
mod review_marks;
mod shortcuts;
mod subagents;
mod suggest;
mod tab_menu;
mod terminal_focus;
pub(crate) mod text_size;
mod updates;
mod usage;
use crate::ui::Load;
mod side_panel;
mod workers;
pub(crate) mod zoom;
use crate::{
    features::editor as live_editor,
    features::kraddies as live_kraddies,
    features::notes as live_notes,
    features::review as live_review,
    features::session as live_session,
    features::settings as live_settings,
    features::variants as live_variants,
    runtime::profile::{self, Environment, Group, Profile},
    Page,
};
#[cfg(test)]
use rune::Key;
#[cfg(test)]
use rune::KeyEvent;
use rune::Tx;
#[derive(Default, Clone, Copy, PartialEq)]
enum Menu {
    #[default]
    Closed,
    Projects,
    Sessions,
    SessionSearch,
    Usage,
    Archive,
    Templates,
    Team,
    Activation,
    Cloud,
    Transfer,
    Toolchain,
    Workspaces,
    Folder,
    Rename,
    CloseShell,
    CloseWorkspace,
    RemoveProject,
    Chats,
    EditorChat,
    EditorTerminals,
    EditorAgents,
    GroupRail {
        x: f32,
        y: f32,
    },
    ExtensionFile {
        x: f32,
        y: f32,
    },
    Rail {
        x: f32,
        y: f32,
    },
    Tab {
        tab: OpenTab,
        x: f32,
    },
    Views,
    Attention,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    Gateway,
    Skills,
    Connect,
    CloudRunners,
    McpServers { is_adding: bool },
}

#[derive(Default)]
pub(crate) struct Model {
    update_check: Load<updates::Check>,
    update_button: updates::Button,
    pub(crate) display: crate::ui::theme::Display,
    wheel: zoom::Wheel,
    pub(crate) viewer: Option<Box<crate::features::chat::viewer::Viewer>>,
    profile: Load<Profile>,
    templates: templates::Picker,
    cloud: cloud::Panel,
    sign_in: sign_in::Form,
    question: question::Form,
    transfer: cloud::transfer::Panel,
    activation: activation::Picker,
    toolchain: toolchain::Picker,
    navigation: navigation::Navigation,
    restore: Option<(String, std::path::PathBuf)>,
    remote_files: ssh::Files,
    shown_distro: Option<String>,
    notes: Load<live_notes::Model>,
    notes_owner: std::sync::Arc<()>,
    usage: usage::Panel,
    pub(crate) settings: Load<live_settings::Model>,
    settings_requested: Option<SettingsPage>,
    pub(crate) variants: live_variants::Model,
    pub(crate) editor: Box<live_editor::Model>,
    pub(crate) kraddies: Box<live_kraddies::Model>,
    pub(crate) start_chat: crate::features::chat::start::Model,
    creation: creation::State,
    editor_chat_filter: rune::TextEdit,
    teams: team::Teams,
    mark: review_marks::Mark,
    folder: workspace::Folder,
    archive: archive::Sheet,
    rename: rename::Rename,
    closing: close_terminal::Closing,
    workspace_close: close_workspace::Closing,
    removal: remove_project::Removal,
    sizes: text_size::Edits,
    pane_edits: panes::Edits,
    closings: closed_chats::Closings,
    pub(crate) chat_covers: usize,
    pub(crate) changes_views: usize,
    pub(crate) terminal_views: usize,
    pub(crate) split_views: usize,
    tab_width: header::TabWidth,
    pub(crate) arcade: arcade::Model,
    pub(crate) drafts: crate::features::drafts::Model,
    pub(crate) inbox: crate::features::attention::Model,
    pub(crate) bridge: crate::runtime::bridge::Bridge,
    pub(crate) extensions: Box<crate::runtime::extensions::Host>,
    pub(crate) extension_toasts: extensions::toasts::Toasts,
    extension_edits: extensions::edits::Edits,
    extension_terminals: extensions::terminals::Terminals,
    extension_target: Option<crate::runtime::extensions::MenuPlace>,
    extension_commands: Vec<crate::runtime::extensions::PaletteCommand>,
    recording: Option<voice::Active>,
    whisper: voice::Engine,
    pub(crate) chat: crate::features::chat::Model,
    pub(crate) detail: Box<live_session::Model>,
    pub(crate) session_file: live_editor::session_file::Preview,
    pub(crate) browser: Box<live_editor::browse::Browser>,
    pub(crate) review: live_review::Model,
    page: Page,
    group: usize,
    session: Option<usize>,
    collapsed: bool,
    rail_size: crate::ui::split::Size,
    inbox_size: crate::ui::split::Size,
    window_width: f32,
    menu: Menu,
    side_panel: side_panel::Memory,
    folds: sidebar::fold::Folds,
    subagents: Box<subagents::Panel>,
    search: Option<content::SessionSearch>,
}
impl Model {
    fn docked(&self, width: f32) -> bool {
        match self.page {
            Page::NewChat | Page::Session | Page::Extension => {
                self.workspace_width(width) + content::FRAME_INSET * 2. >= 700.
            }
            _ => false,
        }
    }
    fn toggle_projects(&mut self, width: f32) {
        if self.docked(width) {
            self.menu = Menu::Closed;
            self.collapsed = !self.collapsed;
        } else {
            self.toggle(Menu::Projects);
        }
    }
    pub(crate) fn environment(&self) -> Option<&Environment> {
        let Load::Ready(p) = &self.profile else {
            return None;
        };
        p.environments.get(p.active)
    }
    pub(crate) fn group(&self) -> Option<&Group> {
        self.environment()?.groups.get(self.group)
    }
    fn selected(&self) -> Option<usize> {
        let sessions = &self.group()?.sessions;
        let explicit = self.session.filter(|index| *index < sessions.len());
        if self.page != Page::Session {
            return explicit;
        }
        explicit
            .or_else(|| sessions.iter().position(|session| session.waiting))
            .or_else(|| (!sessions.is_empty()).then_some(0))
    }
    fn settle_selection(&mut self) {
        if self.session.is_some() {
            return;
        }
        if let Some(index) = self.selected() {
            self.pin_session(index);
        }
    }
    pub(crate) fn settings_ref(&self) -> Option<&live_settings::Model> {
        if let Load::Ready(model) = &self.settings {
            Some(model)
        } else {
            None
        }
    }

    #[cfg(test)]
    pub(crate) fn opening_gateway(&self) -> bool {
        self.page == Page::Settings && self.settings_requested == Some(SettingsPage::Gateway)
    }

    pub(crate) fn gateway_settings(&mut self) {
        self.show_settings(SettingsPage::Gateway);
    }

    pub(crate) fn show_settings(&mut self, page: SettingsPage) {
        self.chat.close_popovers();
        self.detail.close_menu();
        self.navigate(Page::Settings);
        self.settings_requested = Some(page);
    }

    pub(crate) fn settings_mut(&mut self) -> Option<&mut live_settings::Model> {
        if let Load::Ready(model) = &mut self.settings {
            Some(model)
        } else {
            None
        }
    }
    #[cfg(test)]
    pub(crate) fn set_notes(
        &mut self,
        model: live_notes::Model,
        env: krad_domain::EnvironmentData,
    ) {
        self.profile = Load::Ready(Profile {
            environments: vec![env.into()],
            ..Profile::default()
        });
        self.page = Page::Notes;
        self.notes = Load::Ready(model);
    }
    fn reset_notes(&mut self) {
        self.notes_owner = std::sync::Arc::default();
        self.notes = Load::Idle;
    }

    pub(crate) fn notes(&self) -> Option<&live_notes::Model> {
        if let Load::Ready(notes) = &self.notes {
            Some(notes)
        } else {
            None
        }
    }

    pub(crate) fn notes_mut(&mut self) -> Option<&mut live_notes::Model> {
        if let Load::Ready(notes) = &mut self.notes {
            Some(notes)
        } else {
            None
        }
    }
    #[cfg(test)]
    pub(crate) fn set_test_profile(&mut self, profile: Profile) {
        self.profile = Load::Ready(profile);
    }

    fn chat_key(&self) -> Option<krad_protocol::AgentRef> {
        if self.page == Page::Session
            && self.chat_covers > 0
            && !self.detail.context_open()
            && !self.detail.agents_open()
        {
            return None;
        }
        self.selected_chat_key()
    }
    #[cfg(debug_assertions)]
    pub(crate) fn show_snapshot(&mut self, profile: Profile) {
        self.profile = Load::Ready(profile);
        self.session = Some(0);
        self.collapsed = true;
    }
    #[cfg(debug_assertions)]
    pub(crate) fn show_sidebar(&mut self) {
        self.collapsed = false;
    }
    fn local_chat_folder(&self) -> Option<&std::path::Path> {
        let (_, group) = self.local_project()?;
        let session = group.sessions.get(self.selected()?)?;
        let pane = self
            .detail
            .active(session)
            .and_then(|at| session.panes.get(at));
        (session.placement.is_none() && pane.is_none_or(|pane| !pane.cloud))
            .then_some(group.root.as_path())
    }
    fn sync_chat_folder(&mut self) -> bool {
        if self.local_chat_folder() == self.chat.folder.as_deref() {
            return false;
        }
        self.chat.folder = self.local_chat_folder().map(std::path::Path::to_owned);
        true
    }
    pub(crate) fn selected_chat_key(&self) -> Option<krad_protocol::AgentRef> {
        let env = self.environment()?;
        let session = self.group()?.sessions.get(self.selected()?)?;
        let index = if self.page == Page::Editor {
            editor::chat_pane(&self.detail, session)?
        } else {
            self.detail.active(session)?
        };
        let pane = session.panes.get(index)?;
        if !env.local
            && (!matches!(self.page, Page::Session | Page::Editor)
                || pane.cloud
                || session.placement.is_some()
                || !self.ssh_ready(env))
        {
            return None;
        }
        (matches!(self.page, Page::Session | Page::Editor)
            && (!pane.cloud
                || (self.page == Page::Session
                    && session.placement.as_ref().is_some_and(|placement| {
                        self.bridge
                            .cloud_runners()
                            .iter()
                            .any(|r| r.id == placement.runner)
                    })))
            && !self.moving_session(session.id)
            && pane.kind == krad_domain::NodeKind::Chat)
            .then(|| krad_protocol::AgentRef {
                environment: krad_domain::EnvironmentName::new(env.id.clone()),
                terminal: pane.id,
            })
    }
    pub(crate) fn interrupt(&self) {
        if !self.cancel_team() {
            self.bridge.interrupt(self.chat_key());
        }
    }
    pub(crate) fn answer(&mut self, command: krad_protocol::ChatCommand) -> bool {
        let own = matches!(
            (&command, self.chat_key()),
            (krad_protocol::ChatCommand::AnswerAsk { chat, .. }, Some(key)) if *chat == key
        );
        if own {
            self.bridge.answer(self.chat_key(), command)
        } else {
            self.bridge.answer_subagent(command)
        }
    }
    pub(crate) fn submit(&mut self, text: String) -> bool {
        if self.chat.team.is_some() {
            return self.submit_team(text);
        }
        let text = self
            .chat
            .skill_message(self.chat_harness(), &self.skill_settings(), text);
        self.bridge
            .submit(self.chat_key(), text, &self.chat.pictures())
    }
    pub(crate) fn back_to_sessions(&mut self) {
        if self.page == Page::Settings && self.restore_view() {
            return;
        }
        if self.page == Page::NewChat && self.cancel_chat_tab() {
            return;
        }
        self.navigate(Page::Session);
    }
    fn open_session(&mut self, index: usize) {
        if self.session != Some(index) {
            self.pin_session(index);
        }
        self.menu = Menu::Closed;
        self.search = None;
    }
    fn open_in_group(&mut self, group: usize, index: usize) {
        if self.page != Page::Session {
            self.navigate(Page::Session);
        }
        if self.group != group {
            self.select_group(group);
        }
        self.unfold_project(group);
        self.open_session(index);
    }
    fn select_group(&mut self, index: usize) {
        self.leave_project();
        if self.page == Page::NewChat {
            self.navigate(Page::Session);
        }
        if self.page == Page::Review && self.restore.is_some() {
            self.bridge.pause_review(&mut self.review);
        } else {
            self.review = live_review::Model::default();
        }
        self.drafts.bind_editor(None);
        self.group = index;
        self.reset_notes();
        self.session = None;
        self.menu = Menu::Closed;
        self.search = None;
    }
    fn select_environment(&mut self, index: usize) {
        if !matches!(&self.profile, Load::Ready(profile) if index < profile.environments.len()) {
            return;
        }
        self.leave_project();
        if let Load::Ready(profile) = &mut self.profile {
            if let Some(env) = profile.environments.get(index) {
                profile.active = index;
                self.variants.select_environment();
                let group = env.selected_group;
                self.select_group(group);
            }
        }
    }
    pub(crate) fn navigate(&mut self, page: Page) {
        self.cancel_switch();
        if page != Page::Session {
            self.detail.close_raw();
        }
        if page != Page::Variants {
            self.variants.close_diff();
        }
        if self.page == Page::NewChat && page != Page::NewChat {
            self.start_chat.dismiss_picker();
            self.start_chat.dismiss_image_picker();
        }
        if page != Page::Editor {
            self.detail.editor_shell = None;
            self.detail.end_editor_split();
            self.editor.close_search();
        }
        self.settings_requested = None;
        self.remember_view(page);
        let kept = self.kept_session(page);
        if kept.is_none() {
            self.remember_tabs();
        }
        self.kraddies.close();
        self.page = page;
        self.restore_files();
        self.menu = Menu::Closed;
        self.search = None;
        self.session = kept;
        if let Some(index) = kept.filter(|_| page == Page::Session) {
            self.keep_session_open(index);
        }
    }
    fn waiting(&self) -> impl Iterator<Item = (usize, usize, &str)> {
        self.environment()
            .into_iter()
            .flat_map(|env| env.groups.iter().enumerate())
            .flat_map(|(group, g)| {
                g.sessions
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.waiting)
                    .map(move |(index, s)| (group, index, s.title.as_str()))
            })
    }
    pub(crate) fn menu_open(&self) -> bool {
        self.menu != Menu::Closed
    }

    fn toggle(&mut self, menu: Menu) {
        if menu == Menu::Attention {
            self.detail.close_raw();
        }
        self.menu = if self.menu == menu {
            Menu::Closed
        } else {
            menu
        };
    }
    fn search(&mut self, tx: &mut Tx) {
        self.menu = Menu::SessionSearch;
        self.search = Some(content::SessionSearch::new(""));
        tx.focus("Find sessions", false);
    }
}
