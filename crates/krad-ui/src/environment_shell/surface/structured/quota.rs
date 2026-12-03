use gpui_kit::Context;
use krad_domain::{
    AgentPreset, AutoResume, EnvironmentName, LimitAlert, PlanUsage, TerminalId, RESUME_PROMPT,
};
use std::time::SystemTime;

use super::super::super::usage_bar::tracks_plan_usage;
use super::super::super::EnvironmentShell;
use super::super::Backend;
use super::{structured_mut, StructuredChat};

impl StructuredChat {
    fn plan_harness(&self) -> AgentPreset {
        self.harness.adapted_harness()
    }
}

impl EnvironmentShell {
    fn resumes_on_quota(&self, harness: AgentPreset) -> bool {
        self.settings.plan_usage.auto_resume == AutoResume::On && tracks_plan_usage(harness)
    }

    fn quota_usage(&self, env: &EnvironmentName, harness: AgentPreset) -> Option<PlanUsage> {
        self.plan_usage_of(self.env_link(env).host(), harness)
            .cloned()
    }

    pub(super) fn quota_heard(&mut self, env: &EnvironmentName, id: TerminalId, alert: LimitAlert) {
        if let Some(structured) = structured_mut(self, env, id) {
            structured.quota.heard(alert);
        }
    }

    pub(super) fn quota_turn_ended(&mut self, env: &EnvironmentName, id: TerminalId, failed: bool) {
        let Some(harness) =
            structured_mut(self, env, id).map(|structured| structured.plan_harness())
        else {
            return;
        };
        let resumes = self.resumes_on_quota(harness);
        let usage = resumes.then(|| self.quota_usage(env, harness)).flatten();
        let Some(structured) = structured_mut(self, env, id) else {
            return;
        };
        structured
            .quota
            .turn_ended(failed && resumes, usage.as_ref(), SystemTime::now());
        if structured.quota.resume_at().is_some() {
            tracing::info!(
                terminal = id.as_u64(),
                ?harness,
                "chat waits for its plan limit to reset"
            );
        }
    }

    pub(in crate::environment_shell) fn resume_held_chats(&mut self, cx: &mut Context<Self>) {
        let now = SystemTime::now();
        let due: Vec<(EnvironmentName, TerminalId, AgentPreset)> = self
            .envs
            .iter()
            .flat_map(|(env, live)| {
                live.chats.iter().filter_map(move |(id, chat)| {
                    let structured = chat.structured()?;
                    let resume_at = structured.quota.resume_at()?;
                    (now >= resume_at).then(|| (env.clone(), *id, structured.plan_harness()))
                })
            })
            .collect();
        for (env, id, harness) in due {
            if !self.resumes_on_quota(harness) {
                continue;
            }
            let usage = self.quota_usage(&env, harness);
            let Some(chat) = self
                .envs
                .get_mut(&env)
                .and_then(|live| live.chats.get_mut(&id))
            else {
                continue;
            };
            let idle = chat.outbox.messages.is_empty();
            let Backend::Structured(structured) = &mut chat.backend else {
                continue;
            };
            if !structured.quota.take_due(usage.as_ref(), now) {
                continue;
            }
            if !(idle && structured.is_free()) {
                tracing::debug!(
                    terminal = id.as_u64(),
                    "a busy chat skips its resume after the plan limit"
                );
                continue;
            }
            tracing::info!(
                terminal = id.as_u64(),
                ?harness,
                "chat resumes after its plan limit reset"
            );
            self.queue_chat_prompt(&env, id, RESUME_PROMPT, cx);
        }
    }

    pub(in crate::environment_shell::surface) fn cancel_quota_wait(
        &mut self,
        env: &EnvironmentName,
        id: TerminalId,
        cx: &mut Context<Self>,
    ) {
        if let Some(structured) = structured_mut(self, env, id) {
            structured.quota.release();
        }
        cx.notify();
    }
}
