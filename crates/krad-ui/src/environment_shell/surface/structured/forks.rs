use gpui_kit::Context;
use krad_chat::{LiveSession, ModelOffer};
use krad_domain::{
    AgentPreset, Effort, EnvironmentName, GroupId, ModelId, NodeKind, ResumeId, TerminalId,
};
use std::sync::atomic::Ordering;

use super::super::super::sessions::Launch;
use super::super::super::EnvironmentShell;
use super::structured_mut;

fn terminal_choice(
    offers: Option<&[ModelOffer]>,
    model: Option<ModelId>,
    effort: Option<Effort>,
) -> (Option<ModelId>, Option<Effort>) {
    let Some(model) = model else {
        return (None, None);
    };
    let offer =
        offers.and_then(|offers| offers.iter().find(|offer| offer.answers_to(model.as_str())));
    let Some(offer) = offer else {
        return (Some(model), None);
    };
    match effort.filter(|effort| offer.efforts.contains(effort)) {
        Some(effort) => (ModelId::parse(&offer.value).or(Some(model)), Some(effort)),
        None => (Some(model), None),
    }
}

impl EnvironmentShell {
    fn node_resume(
        &self,
        env: &EnvironmentName,
        id: TerminalId,
    ) -> Option<(Option<GroupId>, AgentPreset, ResumeId)> {
        let node = self
            .envs
            .get(env)?
            .data
            .nodes
            .iter()
            .find(|node| node.id == id)?;
        let harness = node.harness.filter(|preset| preset.is_agent())?;
        Some((node.group, harness, node.resume.clone()?))
    }

    pub(in crate::environment_shell) fn continue_in_terminal(
        &mut self,
        id: TerminalId,
        cx: &mut Context<Self>,
    ) {
        let env = self.active.clone();
        let Some((group, harness, resume)) = self.node_resume(&env, id) else {
            return;
        };
        let used = structured_mut(self, &env, id)
            .filter(|_| harness.continues_terminal_with_chat_model())
            .map(|chat| {
                let used = chat
                    .model
                    .as_deref()
                    .and_then(ModelId::parse)
                    .or_else(|| chat.chosen_model.clone());
                (used, chat.effort)
            });
        let (model, effort) = used.map_or((None, None), |(model, effort)| {
            terminal_choice(self.harness_offers(harness), model, effort)
        });
        let Some(live) = self.envs.get_mut(&env) else {
            return;
        };
        live.chats.remove(&id);
        live.pending_chats.remove(&id);
        let cwd = group
            .and_then(|group| live.data.group(group))
            .map(|group| group.root.clone());
        let terminal = harness.history_harness();
        if let Some(node) = live.data.nodes.iter_mut().find(|node| node.id == id) {
            node.kind = NodeKind::Terminal;
            node.harness = Some(terminal);
        }
        let launch = Launch::Resume {
            preset: terminal,
            resume: Some(resume),
            model,
            effort,
        };
        self.start_session(&env, id, launch, cwd, &[]);
        self.store();
        cx.notify();
    }

    pub(in crate::environment_shell) fn return_to_chat(
        &mut self,
        id: TerminalId,
        cx: &mut Context<Self>,
    ) {
        let env = self.active.clone();
        let Some((_, harness, resume)) = self.node_resume(&env, id) else {
            return;
        };
        self.forget_opencode_terminal(&env, id);
        let Some(live) = self.envs.get_mut(&env) else {
            return;
        };
        if let Some(session) = live.sessions.remove(&id) {
            session.cancelled.store(true, Ordering::SeqCst);
            if let Some(killer) = session.killer {
                killer.kill();
            }
        }
        if let Some(node) = live.data.nodes.iter_mut().find(|node| node.id == id) {
            node.kind = NodeKind::Chat;
            node.harness = Some(harness.chat_harness());
        }
        live.pending_chats.insert(id, LiveSession::Resume(resume));
        self.store();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> ModelId {
        ModelId::parse(id).unwrap_or_else(|| unreachable!("{id} is a model id"))
    }

    #[test]
    fn the_terminal_takes_the_chat_s_model_with_an_effort_only_where_it_fits() {
        let offers = [
            ModelOffer {
                value: "gemini-4-hydrogen".to_owned(),
                efforts: vec![Effort::Low, Effort::High, Effort::ExtraHigh],
                aliases: vec!["gemini-4-hydrogen-high".to_owned()],
                ..ModelOffer::default()
            },
            ModelOffer {
                value: "claude-sonnet-4-6".to_owned(),
                ..ModelOffer::default()
            },
        ];
        let offered = Some(&offers[..]);
        let hydrogen_high = Some(model("gemini-4-hydrogen-high"));
        assert_eq!(
            terminal_choice(offered, hydrogen_high.clone(), Some(Effort::ExtraHigh)),
            (Some(model("gemini-4-hydrogen")), Some(Effort::ExtraHigh))
        );
        assert_eq!(
            terminal_choice(offered, hydrogen_high.clone(), Some(Effort::Medium)),
            (hydrogen_high, None)
        );
        assert_eq!(
            terminal_choice(
                offered,
                Some(model("claude-sonnet-4-6")),
                Some(Effort::High)
            ),
            (Some(model("claude-sonnet-4-6")), None)
        );
        assert_eq!(
            terminal_choice(None, Some(model("unknown")), Some(Effort::High)),
            (Some(model("unknown")), None)
        );
        assert_eq!(
            terminal_choice(offered, None, Some(Effort::High)),
            (None, None)
        );
    }
}
