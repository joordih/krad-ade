use super::{Load, Menu, Model, Page};
use crate::{
    features::attention::{AttentionAction, QuietHours},
    runtime::profile::Profile,
};
use krad_protocol::{AttentionNotice, ChatCommand};

impl Model {
    pub(crate) fn profile_ready(&self) -> Option<&Profile> {
        match &self.profile {
            Load::Ready(profile) => Some(profile),
            _ => None,
        }
    }
    fn quiet_hours(&self) -> QuietHours {
        let blocked = match &self.settings {
            Load::Ready(model) => model.quiet_hours_blocked(),
            Load::Failed(_) => Some("Could not load notification settings."),
            Load::Idle | Load::Pending(_) => Some("Loading notification settings…"),
        };
        QuietHours {
            enabled: self.bridge.inbox.settings.quiet_hours.switch.is_on(),
            blocked,
        }
    }

    pub(super) fn poll_inbox(&mut self) -> bool {
        let mut changed = false;
        while let Some(action) = self.inbox.take_action() {
            changed = true;
            match action {
                AttentionAction::Close => self.dismiss_attention(),
                AttentionAction::OpenReview => self.navigate(Page::Review),
                AttentionAction::MarkSeen(notice) => self.bridge.mark_seen(&notice),
                AttentionAction::Answer(command) => {
                    self.bridge.answer_notice(command);
                }
                AttentionAction::RetryNotice(notice) => {
                    self.open_notice(&notice);
                    self.bridge.retry();
                }
                AttentionAction::ToggleQuietHours => {
                    if let Load::Ready(model) = &mut self.settings {
                        model.apply_quiet_hours_shortcut();
                    }
                }
            }
        }
        changed
    }
    pub(super) fn attention_panel(&self, width: f32) -> rune::El {
        crate::features::attention::docked_view(
            &self.inbox,
            &self.bridge.inbox.items,
            &self.bridge.inbox.history,
            &self.bridge.inbox.asks,
            self.profile_ready(),
            self.quiet_hours(),
            width,
        )
    }
    pub(super) fn needs_attention(&self) -> bool {
        if self.bridge.connected() {
            !self.bridge.inbox.items.is_empty()
        } else {
            self.waiting().next().is_some()
        }
    }
    pub(crate) fn dismiss_attention(&mut self) {
        self.menu = Menu::Closed;
    }
    pub(crate) fn answer_notice(&mut self, command: ChatCommand) -> bool {
        self.menu == Menu::Attention && self.bridge.answer_notice(command)
    }
    fn locate(&self, notice: &AttentionNotice) -> Option<(usize, usize, usize, usize)> {
        let Load::Ready(profile) = &self.profile else {
            return None;
        };
        let target = &notice.target;
        let (env_index, env) = profile
            .environments
            .iter()
            .enumerate()
            .find(|(_, env)| env.id == target.environment.as_str())?;
        for (group_index, group) in env.groups.iter().enumerate() {
            for (session_index, session) in group.sessions.iter().enumerate() {
                if let Some(pane) = session
                    .panes
                    .iter()
                    .position(|pane| pane.id == target.terminal)
                {
                    return Some((env_index, group_index, session_index, pane));
                }
            }
        }
        None
    }
    pub(super) fn next_attention(&mut self) {
        let current = self.tab_session().and_then(|session| {
            let pane = session.panes.get(self.detail.active(session)?)?;
            Some((self.environment()?.id.as_str(), pane.id))
        });
        let mut items: Vec<_> = self.bridge.inbox.items.iter().collect();
        items.sort_by_key(|notice| (notice.kind.rank(), notice.at));
        let active = |notice: &AttentionNotice| {
            current == Some((notice.target.environment.as_str(), notice.target.terminal))
        };
        let start = items.iter().copied().position(active).map_or(0, |i| i + 1);
        let next = items
            .iter()
            .copied()
            .cycle()
            .skip(start)
            .take(items.len())
            .find(|notice| !active(notice) && self.locate(notice).is_some())
            .cloned();
        if let Some(notice) = next {
            self.open_notice(&notice);
        } else {
            self.toggle(Menu::Attention);
        }
    }

    pub(crate) fn open_notice(&mut self, notice: &AttentionNotice) {
        if !self.bridge.inbox.items.contains(notice) {
            return;
        }
        let Some((env, group, session, pane)) = self.locate(notice) else {
            return;
        };
        self.navigate(Page::Session);
        if matches!(&self.profile, Load::Ready(profile) if profile.active!=env) {
            self.select_environment(env);
        }
        if self.group != group {
            self.select_group(group);
        }
        self.open_session(session);
        self.detail.hidden.remove(&notice.target.terminal);
        self.detail.select_pane(pane);
        self.bridge.mark_seen(notice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::attention::AttentionAction;
    use crate::{
        shell::{profile, Profile},
        test_support::press,
        State,
    };
    use krad_domain::{
        AskAnswer, AskKind, AttentionKind, AttentionTarget, EnvironmentName, NodeKind,
        PermissionMode, PickedAnswer, Question, QuestionOption, Settings, TerminalId, Timestamp,
        ToolKind,
    };
    use krad_protocol::{AgentRef, ChatAsk, ChatAskId};
    use rune::{row, Env, Runtime};
    use std::time::{Duration, Instant};

    const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
    const LOCAL: &str = "local";

    fn connected(name: &str) -> std::io::Result<State> {
        let mut state = State::default();
        state.home.bridge = crate::runtime::bridge::Bridge::for_project(
            krad_domain::EnvironmentData::empty(EnvironmentName::new(name.into())),
        )?;
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        while !state.home.bridge.connected() {
            state.home.poll(&mut rune::Tx::default());
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(state)
    }

    fn chat(terminal: u64) -> AgentRef {
        AgentRef {
            environment: EnvironmentName::new(LOCAL.into()),
            terminal: TerminalId(terminal),
        }
    }

    fn permission(terminal: u64, can_allow_always: bool) -> ChatAsk {
        ChatAsk {
            chat: chat(terminal),
            ask: ChatAskId(terminal),
            kind: AskKind::Permission {
                tool: "Bash".into(),
                kind: ToolKind::Shell,
                summary: "cargo test".into(),
                title: None,
                edit: None,
            },
            can_allow_always,
        }
    }

    fn question(terminal: u64) -> ChatAsk {
        ChatAsk {
            chat: chat(terminal),
            ask: ChatAskId(terminal),
            kind: AskKind::Questions(vec![Question {
                text: "Keep the fallback?".into(),
                header: None,
                options: vec![QuestionOption {
                    label: "Keep".into(),
                    description: None,
                }],
                multi_select: false,
            }]),
            can_allow_always: false,
        }
    }

    fn plan(terminal: u64) -> ChatAsk {
        ChatAsk {
            chat: chat(terminal),
            ask: ChatAskId(terminal),
            kind: AskKind::Plan {
                plan: "Ship the inbox".into(),
            },
            can_allow_always: false,
        }
    }

    fn finished(terminal: u64, title: &str) -> AttentionNotice {
        AttentionNotice {
            kind: AttentionKind::Finished,
            at: Timestamp::now(),
            title: title.into(),
            target: AttentionTarget::new(EnvironmentName::new(LOCAL.into()), TerminalId(terminal)),
        }
    }

    fn run(state: &mut State, action: AttentionAction) -> bool {
        state.home.inbox.pending_action = Some(action);
        state.home.poll_inbox()
    }

    #[test]
    fn polling_an_empty_inbox_changes_nothing() {
        let mut state = State::default();
        assert!(!state.home.poll_inbox());
    }

    #[test]
    fn close_dismisses_the_attention_menu() {
        let mut state = State::default();
        state.home.menu = Menu::Attention;
        assert!(run(&mut state, AttentionAction::Close));
        assert!(state.home.menu == Menu::Closed);
        assert!(!state.home.poll_inbox());
    }

    #[test]
    fn open_review_navigates_to_the_review_page() {
        let mut state = State::default();
        state.home.menu = Menu::Attention;
        assert!(run(&mut state, AttentionAction::OpenReview));
        assert_eq!(state.home.page, Page::Review);
        assert!(state.home.menu == Menu::Closed);
    }

    #[test]
    fn mark_seen_is_consumed_once() -> std::io::Result<()> {
        let mut state = connected(LOCAL)?;
        let notice = finished(4, "Done");
        state.home.bridge.inbox.items.push(notice.clone());
        assert!(run(&mut state, AttentionAction::MarkSeen(notice)));
        assert!(state.home.inbox.take_action().is_none());
        Ok(())
    }

    #[test]
    fn answers_allow_always_only_when_the_ask_offers_it() -> std::io::Result<()> {
        let mut state = connected(LOCAL)?;
        state.home.bridge.inbox.asks = vec![permission(1, false), permission(2, true)];
        let always = |terminal| ChatCommand::AnswerAsk {
            chat: chat(terminal),
            ask: ChatAskId(terminal),
            answer: AskAnswer::AllowAlways,
        };
        assert!(!state.home.bridge.answer_notice(always(1)));
        assert!(run(&mut state, AttentionAction::Answer(always(2))));
        assert!(!state.home.bridge.answer_notice(always(2)));
        Ok(())
    }

    #[test]
    fn answers_questions_and_plans_from_the_inbox() -> std::io::Result<()> {
        let mut state = connected(LOCAL)?;
        state.home.bridge.inbox.asks = vec![question(1), plan(2)];
        let answer = ChatCommand::AnswerQuestion {
            chat: chat(1),
            ask: ChatAskId(1),
            answers: vec![PickedAnswer {
                question: "Keep the fallback?".into(),
                labels: vec!["Keep".into()],
            }],
        };
        let approve = ChatCommand::ApprovePlan {
            chat: chat(2),
            ask: ChatAskId(2),
            mode: PermissionMode::Manual,
        };
        assert!(run(&mut state, AttentionAction::Answer(answer.clone())));
        assert!(!state.home.bridge.answer_notice(answer));
        assert!(state.home.bridge.answer_notice(approve.clone()));
        assert!(!state.home.bridge.answer_notice(approve));
        Ok(())
    }

    #[test]
    fn answers_are_refused_for_a_mismatched_ask() -> std::io::Result<()> {
        let mut state = connected(LOCAL)?;
        state.home.bridge.inbox.asks = vec![question(1)];
        let wrong = ChatCommand::AnswerQuestion {
            chat: chat(1),
            ask: ChatAskId(9),
            answers: vec![PickedAnswer {
                question: "Keep the fallback?".into(),
                labels: vec!["Keep".into()],
            }],
        };
        assert!(!state.home.bridge.answer_notice(wrong));
        assert!(!state
            .home
            .bridge
            .answer_notice(ChatCommand::Interrupt { chat: chat(1) }));
        Ok(())
    }

    #[test]
    fn inbox_quiet_hours_saves_and_tracks_the_runtime_without_opening_settings(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            crate::features::palette::TestProject::new("quiet-hours", &["project/example.txt"])?;
        let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
        let mut state = State::default();
        state.home.bridge = crate::runtime::bridge::Bridge::for_client(conn.client.clone())?;
        state.home.settings = Load::Ready(crate::features::settings::Model::from_settings(
            Settings::default(),
        ));
        state.home.profile = Load::Ready(Profile::default());
        let mut rt = Runtime::new(
            state,
            |s, _| s.home.attention_panel(440.),
            (440., 900.),
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        let file = krad_store::settings_file_in(&dir.0);
        for (step, expected) in [false, true, false].into_iter().enumerate() {
            if step > 0 {
                press(&mut rt, "Quiet hours");
            }
            let deadline = Instant::now() + CONNECT_TIMEOUT;
            loop {
                rt.update(|s, tx| {
                    s.home.poll(tx);
                });
                rt.frame(0.01);
                let quiet = rt.state.home.quiet_hours();
                if quiet.blocked.is_none() && quiet.enabled == expected {
                    break;
                }
                assert!(Instant::now() < deadline, "{:?}", quiet.blocked);
                std::thread::sleep(Duration::from_millis(5));
            }
            if step > 0 {
                let saved: Settings = serde_json::from_slice(&std::fs::read(&file)?)?;
                assert_eq!(saved.attention.quiet_hours.switch.is_on(), expected);
            }
        }
        Ok(())
    }

    #[test]
    fn attention_panel_shows_cards_and_earlier_history() {
        let mut state = State::default();
        state.home.bridge.inbox.items = vec![finished(4, "Model picker finished")];
        state.home.bridge.inbox.history = vec![finished(9, "Pipeline passed")];
        let mut rt = Runtime::new(
            state,
            |s, cx| {
                let (width, _) = cx.window_size();
                row().w_full().h_full().child(s.home.attention_panel(width))
            },
            (440., 900.),
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        assert!(rt.find("notice-local-4-Finished").is_some());
        assert!(rt.find("earlier-today").is_some());
        assert!(rt.find("history-0").is_some());
        press(&mut rt, "review-notice-local-4-Finished");
        assert!(rt.state.home.poll_inbox());
        assert_eq!(rt.state.home.page, Page::Review);
    }

    fn environment(name: &str) -> profile::Environment {
        let panes = [1, 2].map(|id| profile::Pane {
            text_scale: krad_domain::TextScale::default(),
            id: TerminalId(id),
            cloud: false,
            title: "Shared title".into(),
            kind: NodeKind::Chat,
            lines: std::sync::Arc::default(),
            file: None,
            transcript: None,
            extension: None,
        });
        profile::Environment {
            id: name.into(),
            name: name.into(),
            local: true,
            groups: vec![profile::Group {
                name: "Project".into(),
                sessions: vec![profile::Session {
                    title: "Session".into(),
                    panes: panes.into(),
                    id: Some(krad_domain::SessionId(1)),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn next_attention_skips_stale_targets_restores_closed_tabs_and_wraps() {
        let mut state = State::default();
        let home = &mut state.home;
        home.profile = Load::Ready(Profile {
            environments: vec![environment("first"), environment("second")],
            ..Default::default()
        });
        home.open_in_group(0, 0);
        home.detail.hidden.insert(TerminalId(2));
        home.bridge.inbox.items = [("first", 1), ("first", 9), ("first", 2), ("second", 1)]
            .map(|(name, id)| AttentionNotice {
                kind: AttentionKind::Ask,
                at: Timestamp::now(),
                title: "Question".into(),
                target: AttentionTarget::new(EnvironmentName::new(name.into()), TerminalId(id)),
            })
            .into();
        home.bridge.inbox.items[0].kind = AttentionKind::Finished;
        home.bridge.inbox.items[2].kind = AttentionKind::Permission;
        home.bridge.inbox.items.swap(2, 3);
        for (workspace, index) in [("first", 1), ("second", 0), ("first", 0)] {
            home.next_attention();
            assert_eq!(
                home.environment().map(|env| env.id.as_str()),
                Some(workspace)
            );
            assert_eq!(
                home.tab_session()
                    .and_then(|session| home.detail.active(session)),
                Some(index)
            );
            assert!(!home.detail.hidden.contains(&TerminalId(2)));
        }
        home.bridge.inbox.items.truncate(1);
        home.next_attention();
        assert!(home.menu == Menu::Attention);
    }

    #[test]
    fn opening_notice_switches_workspace_and_selects_exact_pane() -> std::io::Result<()> {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![environment("first"), environment("second")],
            ..Default::default()
        });
        let target = EnvironmentName::new("second".into());
        state.home.bridge = crate::runtime::bridge::Bridge::for_project(
            krad_domain::EnvironmentData::empty(target.clone()),
        )?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !state.home.bridge.connected() {
            state.home.poll(&mut rune::Tx::default());
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let notice = AttentionNotice {
            kind: AttentionKind::Permission,
            at: Timestamp::now(),
            title: "Inspect file".into(),
            target: AttentionTarget::new(target, TerminalId(2)),
        };
        state.home.bridge.inbox.items.push(notice);
        let mut rt = Runtime::new(
            state,
            crate::view,
            crate::WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        press(&mut rt, "Attention");
        press(&mut rt, "open-notice-second-2-Permission");
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        assert!(rt.find("live-attention").is_none());
        let key = rt
            .state
            .home
            .chat_key()
            .ok_or_else(|| std::io::Error::other("Missing chat"))?;
        assert_eq!(key.environment.as_str(), "second");
        assert_eq!(key.terminal, TerminalId(2));
        press(&mut rt, "Show side panel");
        rt.settle_all();
        rt.frame(0.);
        for (name, left, width) in [
            ("session-rail", 8., 240.),
            ("session-chat", 248., 576.),
            ("session-side", 832., 600.),
        ] {
            let rect = rt.presented(name).map(|(r, _)| r);
            assert!(
                rect.is_some_and(|[x, _, w, _]| (x - left).abs() < 0.1 && (w - width).abs() < 0.1),
                "{name} at {rect:?}"
            );
        }
        press(&mut rt, "Terminal");
        assert!(rt.find("terminal-content").is_some());
        press(&mut rt, "Files changed");
        assert!(rt.find("changes-content").is_some());
        Ok(())
    }
}
