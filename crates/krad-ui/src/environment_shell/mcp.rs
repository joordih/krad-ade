mod tray;

use gpui_kit::Context;
use krad_domain::{McpProjectTrust, Settings};
use krad_protocol::{Command, SettingsCommand};
use std::path::Path;
use std::rc::Rc;

use super::EnvironmentShell;

impl EnvironmentShell {
    pub(super) fn set_mcp_project_trust(
        &mut self,
        folder: &Path,
        trust: McpProjectTrust,
        cx: &mut Context<Self>,
    ) {
        let mut next = Settings::clone(&self.runtime.settings);
        next.mcp.set_project_trust(folder, trust);
        self.apply_optimistic_settings(next, cx);
        self.send_checked(
            Command::Settings(SettingsCommand::SetMcpProjectTrust {
                folder: folder.to_path_buf(),
                trust,
            }),
            cx,
        );
    }

    pub(super) fn forget_mcp_project(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let mut next = Settings::clone(&self.runtime.settings);
        next.mcp.forget_project(folder);
        self.apply_optimistic_settings(next, cx);
        self.send_checked(
            Command::Settings(SettingsCommand::ForgetMcpProjectTrust {
                folder: folder.to_path_buf(),
            }),
            cx,
        );
    }

    fn apply_optimistic_settings(&mut self, next: Settings, cx: &mut Context<Self>) {
        if let Some(kept) = self
            .runtime
            .view
            .update(cx, |model, _| model.settings.send(next))
        {
            self.runtime.settings = Rc::clone(&kept);
        }
        cx.notify();
    }
}
