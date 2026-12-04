use gpui_kit::{AppContext as _, Context, Div, InteractiveElement};

use super::cloud::CloudAction;
use super::palette::{PALETTE_TOP, PALETTE_W};
use super::EnvironmentShell;
use crate::app_commands::{
    app_command, BringCloudSessionHome, CheckForUpdates, CloseEnvironment, CloseFocusedTerminal,
    CloseViewer, CompareVariants, HatchKraddie, NewCloudSession, NewGroup, NewSessionFromIssue,
    NewSessionFromTemplate, NewWorktree, NewWslTerminal, OpenArchive, OpenCloudRequest,
    PushCloudBranch, ReloadWorkspace, RemoveGroup, RemoveWorktree, RenameEnvironment,
    RenameFocusedTerminal, ReviewSessionChanges, RunVariants, SelectToolchain, SendSessionToCloud,
    ToggleDarkMode, ToggleUsageBar, APP_COMMANDS,
};
use krad_domain::{AppCommandInfo, PerformOutcome};
use krad_protocol::{ClientCommand, Command, PerformRequested};

impl EnvironmentShell {
    pub(super) fn declare_app_commands(&self) {
        let commands = APP_COMMANDS
            .iter()
            .map(|command| AppCommandInfo {
                id: command.id.to_owned(),
                title: command.title.to_owned(),
            })
            .collect();
        self.runtime
            .client
            .post(Command::Client(ClientCommand::Declare { commands }));
    }

    pub(super) fn perform_requested(
        &mut self,
        requested: &PerformRequested,
        cx: &mut Context<Self>,
    ) {
        let Some(handle) = self.window_in_front() else {
            return;
        };
        let outcome = match app_command(&requested.command) {
            Some(command) => {
                let action = command.action();
                let ran = cx.update_window(handle, |_, window, cx| {
                    window.dispatch_action(action, cx);
                });
                if ran.is_err() {
                    return;
                }
                PerformOutcome::Done
            }
            None => PerformOutcome::UnknownCommand,
        };
        self.runtime
            .client
            .post(Command::Client(ClientCommand::Performed {
                call: requested.call,
                outcome,
            }));
    }

    pub(super) fn with_app_command_actions(element: Div, cx: &mut Context<Self>) -> Div {
        element
            .on_action(cx.listener(|this, _: &ReviewSessionChanges, _, cx| {
                this.open_session_changes(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenArchive, window, cx| {
                this.open_selected_archive(window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewCloudSession, _, cx| {
                this.new_cloud_session_in_selected(cx);
            }))
            .on_action(cx.listener(|this, _: &SendSessionToCloud, _, cx| {
                this.run_cloud_action(CloudAction::Send, None, (PALETTE_W, PALETTE_TOP), cx);
            }))
            .on_action(cx.listener(|this, _: &PushCloudBranch, _, cx| {
                this.run_cloud_action(CloudAction::Push, None, (PALETTE_W, PALETTE_TOP), cx);
            }))
            .on_action(cx.listener(|this, _: &OpenCloudRequest, _, cx| {
                this.run_cloud_action(CloudAction::OpenRequest, None, (PALETTE_W, PALETTE_TOP), cx);
            }))
            .on_action(cx.listener(|this, _: &BringCloudSessionHome, _, cx| {
                this.run_cloud_action(CloudAction::BringHome, None, (PALETTE_W, PALETTE_TOP), cx);
            }))
            .on_action(cx.listener(|this, _: &RunVariants, window, cx| {
                this.open_variants_draft(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CompareVariants, _, cx| {
                this.open_variants_view(cx);
            }))
            .on_action(cx.listener(|this, _: &NewGroup, window, cx| {
                this.prompt_new_group(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RemoveGroup, _, cx| {
                this.remove_selected_group(cx);
            }))
            .on_action(cx.listener(|this, _: &NewWorktree, _, cx| {
                this.start_new_worktree(cx);
            }))
            .on_action(cx.listener(|this, _: &RemoveWorktree, _, cx| {
                this.remove_selected_worktree(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseViewer, _, cx| {
                this.close_viewer(cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToolchain, _, cx| {
                this.select_focused_toolchain(cx);
            }))
            .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| {
                this.ask_for_app_update(cx);
            }))
            .on_action(cx.listener(|this, _: &NewSessionFromTemplate, _, cx| {
                this.open_template_picker(cx);
            }))
            .on_action(cx.listener(|this, _: &NewSessionFromIssue, _, cx| {
                this.open_issue_picker(cx);
            }))
            .on_action(cx.listener(|this, _: &HatchKraddie, window, cx| {
                this.open_kraddie_editor(None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewWslTerminal, _, cx| {
                this.add_wsl_terminal(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleDarkMode, _, cx| {
                this.toggle_appearance(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseFocusedTerminal, window, cx| {
                this.close_focused(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseEnvironment, _, cx| {
                let active = this.active.clone();
                this.close_env(&active, cx);
            }))
            .on_action(cx.listener(|this, _: &RenameFocusedTerminal, _, cx| {
                this.start_rename_focused(cx);
            }))
            .on_action(cx.listener(|this, _: &RenameEnvironment, _, cx| {
                let active = this.active.clone();
                this.start_rename_env(&active, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleUsageBar, _, cx| {
                this.toggle_usage_bar(cx);
            }))
            .on_action(cx.listener(|this, _: &ReloadWorkspace, _, cx| {
                this.reload_workspace(cx);
            }))
    }
}
