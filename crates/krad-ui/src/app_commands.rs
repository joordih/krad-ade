use gpui_kit::{actions, Action, App, Global, KeyBinding, KeyBindingContextPredicate};
use krad_domain::{EnvironmentView, UserKeymap};
use std::rc::Rc;

use crate::actions::{
    CloseAllTabs, CloseTab, CopySelection, FindInFiles, NavigateBack, NavigateForward, NewAgent,
    NewChat, NextWaitingAgent, OpenSettings, PasteClipboard, QuickOpen, SearchTerminal,
    SendBackTab, SendTab, SplitTerminal, TextLarger, TextReset, TextSmaller, ToggleActivity,
    ToggleAttentionInbox, ToggleAutomations, ToggleFps, ToggleKraddies, ToggleMinimap,
    TogglePalette, ToggleSidePanel, ToggleSidebar, ToggleWorkMode, SHELL_KEY_CONTEXT,
};
use crate::components::IconName;

actions!(
    krad,
    [
        ReviewSessionChanges,
        OpenArchive,
        NewCloudSession,
        SendSessionToCloud,
        PushCloudBranch,
        OpenCloudRequest,
        BringCloudSessionHome,
        RunVariants,
        CompareVariants,
        NewGroup,
        RemoveGroup,
        NewWorktree,
        RemoveWorktree,
        CloseViewer,
        SelectToolchain,
        CheckForUpdates,
        NewSessionFromTemplate,
        NewSessionFromIssue,
        HatchKraddie,
        NewWslTerminal,
        ToggleDarkMode,
        CloseFocusedTerminal,
        CloseEnvironment,
        RenameFocusedTerminal,
        RenameEnvironment,
        ToggleUsageBar,
        ReloadWorkspace
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum CommandCategory {
    GroupsAndGit,
    View,
    Shortcut,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AppCommand {
    pub(crate) id: &'static str,
    pub(crate) title: &'static str,
    pub(crate) category: CommandCategory,
    pub(crate) glyph: IconName,
    pub(crate) opens: Option<EnvironmentView>,
    action: fn() -> Box<dyn Action>,
}

impl AppCommand {
    pub(crate) fn action(&self) -> Box<dyn Action> {
        (self.action)()
    }
}

const fn command(
    id: &'static str,
    title: &'static str,
    category: CommandCategory,
    glyph: IconName,
    action: fn() -> Box<dyn Action>,
) -> AppCommand {
    AppCommand {
        id,
        title,
        category,
        glyph,
        opens: None,
        action,
    }
}

const fn opening(command: AppCommand, view: EnvironmentView) -> AppCommand {
    AppCommand {
        opens: Some(view),
        ..command
    }
}

use CommandCategory::{GroupsAndGit, Shortcut, View};

pub(crate) const APP_COMMANDS: [AppCommand; 56] = [
    command(
        "session.review_changes",
        "Review session changes…",
        GroupsAndGit,
        IconName::Tasks,
        || Box::new(ReviewSessionChanges),
    ),
    command(
        "group.open_archive",
        "Open the group's Archive…",
        GroupsAndGit,
        IconName::Book,
        || Box::new(OpenArchive),
    ),
    command(
        "cloud.new_session",
        "New cloud session…",
        GroupsAndGit,
        IconName::Cloud,
        || Box::new(NewCloudSession),
    ),
    command(
        "cloud.send_session",
        "Send session to cloud…",
        GroupsAndGit,
        IconName::Cloud,
        || Box::new(SendSessionToCloud),
    ),
    command(
        "cloud.push_branch",
        "Push the cloud session's branch",
        GroupsAndGit,
        IconName::Cloud,
        || Box::new(PushCloudBranch),
    ),
    command(
        "cloud.open_request",
        "Open a pull request from the cloud session",
        GroupsAndGit,
        IconName::Cloud,
        || Box::new(OpenCloudRequest),
    ),
    command(
        "cloud.bring_home",
        "Bring the cloud session to local",
        GroupsAndGit,
        IconName::Cloud,
        || Box::new(BringCloudSessionHome),
    ),
    command(
        "variants.run",
        "Run the task as variants…",
        GroupsAndGit,
        IconName::Workflow,
        || Box::new(RunVariants),
    ),
    command(
        "variants.compare",
        "Compare variants",
        GroupsAndGit,
        IconName::Workflow,
        || Box::new(CompareVariants),
    ),
    command(
        "group.new",
        "New group from a folder…",
        GroupsAndGit,
        IconName::FolderAdd,
        || Box::new(NewGroup),
    ),
    command(
        "group.remove",
        "Remove selected group",
        GroupsAndGit,
        IconName::Minus,
        || Box::new(RemoveGroup),
    ),
    command(
        "worktree.new",
        "New worktree from selected group…",
        GroupsAndGit,
        IconName::GitBranch,
        || Box::new(NewWorktree),
    ),
    command(
        "worktree.remove",
        "Remove selected worktree",
        GroupsAndGit,
        IconName::Minus,
        || Box::new(RemoveWorktree),
    ),
    command(
        "file.close_viewer",
        "Close file viewer",
        GroupsAndGit,
        IconName::Close,
        || Box::new(CloseViewer),
    ),
    command(
        "view.toggle_work_mode",
        "Switch work mode",
        View,
        IconName::Layers,
        || Box::new(ToggleWorkMode),
    ),
    command(
        "toolchain.select",
        "Select toolchain…",
        View,
        IconName::Layers,
        || Box::new(SelectToolchain),
    ),
    command(
        "app.settings",
        "Settings…",
        View,
        IconName::Settings,
        || Box::new(OpenSettings),
    ),
    command(
        "app.check_for_updates",
        "Check for updates",
        View,
        IconName::Refresh,
        || Box::new(CheckForUpdates),
    ),
    command(
        "agent.new",
        "New agent with a prompt…",
        View,
        IconName::Magic,
        || Box::new(NewAgent),
    ),
    command(
        "session.new_from_template",
        "New session from a template…",
        View,
        IconName::Layers,
        || Box::new(NewSessionFromTemplate),
    ),
    command(
        "session.new_from_issue",
        "Start a session from an issue…",
        View,
        IconName::Flag,
        || Box::new(NewSessionFromIssue),
    ),
    command(
        "attention.next",
        "Go to the next agent waiting for you",
        View,
        IconName::Bell,
        || Box::new(NextWaitingAgent),
    ),
    command(
        "attention.toggle_inbox",
        "Toggle attention inbox",
        View,
        IconName::Bell,
        || Box::new(ToggleAttentionInbox),
    ),
    opening(
        command(
            "view.toggle_automations",
            "Toggle automations view",
            View,
            IconName::Flash,
            || Box::new(ToggleAutomations),
        ),
        EnvironmentView::Automations,
    ),
    opening(
        command(
            "view.toggle_kraddies",
            "Toggle Kraddies view",
            View,
            IconName::Kraddie,
            || Box::new(ToggleKraddies),
        ),
        EnvironmentView::Kraddies,
    ),
    command(
        "kraddie.hatch",
        "Hatch a Kraddie…",
        View,
        IconName::Kraddie,
        || Box::new(HatchKraddie),
    ),
    command(
        "terminal.new_wsl",
        "New WSL terminal (bash)",
        View,
        IconName::Terminal,
        || Box::new(NewWslTerminal),
    ),
    command(
        "view.toggle_fps",
        "Toggle FPS",
        View,
        IconName::Flow,
        || Box::new(ToggleFps),
    ),
    command(
        "view.toggle_dark_mode",
        "Toggle dark mode",
        View,
        IconName::Moon,
        || Box::new(ToggleDarkMode),
    ),
    command(
        "terminal.close_focused",
        "Close focused terminal",
        View,
        IconName::Close,
        || Box::new(CloseFocusedTerminal),
    ),
    command(
        "environment.close",
        "Close environment",
        View,
        IconName::Close,
        || Box::new(CloseEnvironment),
    ),
    command(
        "terminal.rename_focused",
        "Rename focused terminal",
        View,
        IconName::Note,
        || Box::new(RenameFocusedTerminal),
    ),
    command(
        "environment.rename",
        "Rename environment",
        View,
        IconName::Note,
        || Box::new(RenameEnvironment),
    ),
    command(
        "view.toggle_utilities",
        "Toggle utilities panel",
        View,
        IconName::PanelBottom,
        || Box::new(ToggleActivity),
    ),
    command(
        "view.toggle_usage_bar",
        "Toggle usage bar",
        View,
        IconName::PanelBottom,
        || Box::new(ToggleUsageBar),
    ),
    command(
        "view.toggle_sidebar",
        "Toggle sidebar",
        View,
        IconName::SidebarLeft,
        || Box::new(ToggleSidebar),
    ),
    command(
        "view.toggle_side_panel",
        "Toggle side panel",
        View,
        IconName::SidebarRight,
        || Box::new(ToggleSidePanel),
    ),
    command(
        "view.toggle_minimap",
        "Toggle minimap",
        View,
        IconName::ListView,
        || Box::new(ToggleMinimap),
    ),
    command(
        "app.reload_workspace",
        "Reload workspace",
        View,
        IconName::Refresh,
        || Box::new(ReloadWorkspace),
    ),
    command(
        "palette.toggle",
        "Command palette",
        Shortcut,
        IconName::Search,
        || Box::new(TogglePalette),
    ),
    command("chat.new", "New chat", Shortcut, IconName::Chat, || {
        Box::new(NewChat)
    }),
    command(
        "terminal.split",
        "Split terminal",
        Shortcut,
        IconName::Terminal,
        || Box::new(SplitTerminal),
    ),
    command("tab.close", "Close tab", Shortcut, IconName::Close, || {
        Box::new(CloseTab)
    }),
    command(
        "tab.close_all",
        "Close all tabs",
        Shortcut,
        IconName::Close,
        || Box::new(CloseAllTabs),
    ),
    command(
        "terminal.copy",
        "Copy",
        Shortcut,
        IconName::Terminal,
        || Box::new(CopySelection),
    ),
    command(
        "terminal.paste",
        "Paste",
        Shortcut,
        IconName::Terminal,
        || Box::new(PasteClipboard),
    ),
    command(
        "terminal.search",
        "Search the terminal",
        Shortcut,
        IconName::Search,
        || Box::new(SearchTerminal),
    ),
    command(
        "file.quick_open",
        "Quick open",
        Shortcut,
        IconName::File,
        || Box::new(QuickOpen),
    ),
    command(
        "search.in_files",
        "Find in files",
        Shortcut,
        IconName::Search,
        || Box::new(FindInFiles),
    ),
    command(
        "text.larger",
        "Larger text",
        Shortcut,
        IconName::Note,
        || Box::new(TextLarger),
    ),
    command(
        "text.smaller",
        "Smaller text",
        Shortcut,
        IconName::Note,
        || Box::new(TextSmaller),
    ),
    command(
        "text.reset",
        "Reset text size",
        Shortcut,
        IconName::Note,
        || Box::new(TextReset),
    ),
    command("navigate.back", "Go back", Shortcut, IconName::Flow, || {
        Box::new(NavigateBack)
    }),
    command(
        "navigate.forward",
        "Go forward",
        Shortcut,
        IconName::Flow,
        || Box::new(NavigateForward),
    ),
    command(
        "tab.send",
        "Send tab to the next pane",
        Shortcut,
        IconName::Flow,
        || Box::new(SendTab),
    ),
    command(
        "tab.send_back",
        "Send tab to the previous pane",
        Shortcut,
        IconName::Flow,
        || Box::new(SendBackTab),
    ),
];

pub(crate) fn app_command(id: &str) -> Option<&'static AppCommand> {
    APP_COMMANDS.iter().find(|command| command.id == id)
}

#[derive(Clone, Default)]
pub struct UserKeys {
    pub(crate) bindings: Vec<KeyBinding>,
}

impl Global for UserKeys {}

#[derive(Debug, PartialEq, Eq)]
pub enum KeymapProblem {
    UnknownCommand(String),
    Unbindable { keys: String, reason: String },
}

impl std::fmt::Display for KeymapProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCommand(id) => write!(formatter, "{UNKNOWN_COMMAND} \"{id}\""),
            Self::Unbindable { keys, reason } => {
                write!(formatter, "{UNBINDABLE} \"{keys}\": {reason}")
            }
        }
    }
}

impl std::error::Error for KeymapProblem {}

const UNKNOWN_COMMAND: &str = "keymap.json names no app command";
const UNBINDABLE: &str = "keymap.json cannot bind";

fn context_of(context: Option<&str>) -> Option<Rc<KeyBindingContextPredicate>> {
    KeyBindingContextPredicate::parse(context.unwrap_or(SHELL_KEY_CONTEXT))
        .ok()
        .map(Rc::new)
}

pub fn user_key_bindings(keymap: &UserKeymap, cx: &App) -> (Vec<KeyBinding>, Vec<KeymapProblem>) {
    let mut bindings = Vec::new();
    let mut problems = Vec::new();
    for (context, keys, id) in keymap.bindings() {
        let Some(command) = app_command(id) else {
            problems.push(KeymapProblem::UnknownCommand(id.to_owned()));
            continue;
        };
        match KeyBinding::load(keys, command.action(), context_of(context), false, None, cx) {
            Ok(binding) => bindings.push(binding),
            Err(error) => problems.push(KeymapProblem::Unbindable {
                keys: keys.to_owned(),
                reason: error.to_string(),
            }),
        }
    }
    (bindings, problems)
}

pub fn bind_user_keys(keymap: &UserKeymap, cx: &mut App) -> Vec<KeymapProblem> {
    let (bindings, problems) = user_key_bindings(keymap, cx);
    cx.set_global(UserKeys {
        bindings: bindings.clone(),
    });
    cx.bind_keys(bindings);
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_app_command_has_its_own_id_and_action() {
        let ids: HashSet<&str> = APP_COMMANDS.iter().map(|command| command.id).collect();
        assert_eq!(ids.len(), APP_COMMANDS.len());
        let actions: HashSet<&str> = APP_COMMANDS
            .iter()
            .map(|command| command.action().name())
            .collect();
        assert_eq!(actions.len(), APP_COMMANDS.len());
        assert!(APP_COMMANDS
            .iter()
            .all(|command| command.id.contains('.') && !command.title.is_empty()));
    }

    #[test]
    fn a_command_is_found_by_its_id() {
        assert_eq!(
            app_command("view.toggle_sidebar").map(|command| command.action().name()),
            Some(ToggleSidebar.name())
        );
        assert!(app_command("view.nothing").is_none());
    }
}
