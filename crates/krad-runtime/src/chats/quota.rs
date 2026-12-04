use krad_domain::{
    tracks_plan_usage, AgentPreset, AutoResume, Host, LimitAlert, PlanUsage, Prompt, RESUME_PROMPT,
};
use krad_protocol::{AgentRef, Reply};
use std::time::SystemTime;

use super::chat::Chat;
use super::{ChatWork, Chats};

fn resumes_on_quota(harness: AgentPreset, auto_resume: AutoResume) -> bool {
    auto_resume == AutoResume::On && tracks_plan_usage(harness)
}

pub(super) fn heard(chat: &mut Chat, alert: LimitAlert) {
    chat.quota.heard(alert);
}

pub(super) fn turn_ended(chat: &mut Chat, failed: bool, work: &ChatWork<'_>) {
    let harness = chat.harness.adapted_harness();
    let resumes = resumes_on_quota(harness, work.facts.settings.plan_usage.auto_resume);
    let usage = resumes
        .then(|| work.usage.usage(&(chat.place.host.clone(), harness)))
        .flatten();
    chat.quota
        .turn_ended(failed && resumes, usage, SystemTime::now());
    if chat.quota.resume_at().is_some() {
        tracing::info!(
            terminal = chat.id.terminal.0,
            harness = ?chat.harness,
            "chat waits for its plan limit to reset"
        );
    }
}

impl Chats {
    pub(crate) fn quota_due(
        &self,
        now: SystemTime,
        auto_resume: AutoResume,
    ) -> Vec<(AgentRef, Host, AgentPreset)> {
        self.open
            .iter()
            .filter(|(_, chat)| resumes_on_quota(chat.harness.adapted_harness(), auto_resume))
            .filter(|(_, chat)| chat.quota.resume_at().is_some_and(|at| now >= at))
            .map(|(id, chat)| {
                (
                    id.clone(),
                    chat.place.host.clone(),
                    chat.harness.adapted_harness(),
                )
            })
            .collect()
    }

    pub(crate) fn resume_quota(
        &mut self,
        id: &AgentRef,
        usage: Option<&PlanUsage>,
        now: SystemTime,
    ) -> bool {
        let Some(chat) = self.open.get_mut(id) else {
            return false;
        };
        let idle = chat.outbox.is_empty();
        if !chat.quota.take_due(usage, now) {
            return false;
        }
        if !(idle && chat.is_free()) {
            tracing::debug!("a busy chat skips its resume after the plan limit");
            return false;
        }
        chat.outbox
            .push_back(Prompt::new(RESUME_PROMPT, Vec::new()));
        tracing::info!("chat resumes after its plan limit reset");
        true
    }

    pub(super) fn cancel_quota_wait(&mut self, id: &AgentRef) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return Reply::Accepted;
        };
        chat.quota.release();
        Reply::Accepted
    }
}
