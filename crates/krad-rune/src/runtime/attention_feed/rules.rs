use krad_domain::{
    AttentionSettings, AttentionTarget, EnvironmentChange, EnvironmentData, EnvironmentName,
    SessionAttention, SessionId,
};
use krad_protocol::{AttentionNotice, EventKind, Snapshot};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Rules {
    pub(super) settings: AttentionSettings,
    muted: HashMap<AttentionTarget, SessionId>,
}

impl Rules {
    pub(super) fn from_snapshot(snapshot: &Snapshot) -> Self {
        let mut rules = Self {
            settings: snapshot.settings.attention,
            muted: HashMap::new(),
        };
        for env in &snapshot.environments {
            rules.open(env);
        }
        rules
    }

    fn open(&mut self, env: &EnvironmentData) {
        for session in &env.sessions {
            self.add(&env.name, session);
        }
    }

    fn add(&mut self, env: &EnvironmentName, session: &krad_domain::Session) -> bool {
        if session.attention != SessionAttention::Muted {
            return false;
        }
        self.muted.extend(
            session
                .tiles()
                .map(|id| (AttentionTarget::new(env.clone(), id), session.id)),
        );
        true
    }

    fn remove(&mut self, env: &EnvironmentName, session: Option<SessionId>) -> bool {
        let old = self.muted.len();
        self.muted
            .retain(|target, id| &target.environment != env || session.is_some_and(|s| s != *id));
        self.muted.len() != old
    }

    pub(super) fn update(&mut self, event: &EventKind) -> bool {
        match event {
            EventKind::SettingsChanged { settings } if self.settings != settings.attention => {
                self.settings = settings.attention;
                true
            }
            EventKind::EnvironmentClosed { environment } => self.remove(environment, None),
            EventKind::EnvironmentOpened { environment } => {
                let changed = self.remove(&environment.name, None);
                let old = self.muted.len();
                self.open(environment);
                changed || self.muted.len() != old
            }
            EventKind::EnvironmentChanged {
                environment,
                changes,
                ..
            } => {
                let mut changed = false;
                for change in changes {
                    match change {
                        EnvironmentChange::Session { session, .. } => {
                            changed |= self.remove(environment, Some(session.id));
                            changed |= self.add(environment, session);
                        }
                        EnvironmentChange::SessionRemoved { id } => {
                            changed |= self.remove(environment, Some(*id));
                        }
                        _ => {}
                    }
                }
                changed
            }
            _ => false,
        }
    }

    pub(super) fn session(&self, target: &AttentionTarget) -> SessionAttention {
        if self.muted.contains_key(target) {
            SessionAttention::Muted
        } else {
            SessionAttention::Notify
        }
    }

    pub(super) fn count(&self, waiting: &[AttentionNotice]) -> u32 {
        let count = waiting
            .iter()
            .filter(|notice| {
                self.settings
                    .counts(notice.kind, self.session(&notice.target))
            })
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AttentionKind, SessionSpec, Settings, Switch, TerminalId, Timestamp};

    #[test]
    fn badge_tracks_mutes_by_workspace_and_applied_preferences() -> Result<(), &'static str> {
        let mut rules = Rules::default();
        let notice = |name: &str, kind| AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new(name.into()), TerminalId(7)),
            kind,
            at: Timestamp::now(),
            title: String::new(),
        };
        let items = [
            notice("one", AttentionKind::Permission),
            notice("two", AttentionKind::Finished),
        ];
        assert_eq!(rules.count(&items), 2);
        let mut env = EnvironmentData::empty(items[0].target.environment.clone());
        let id = env.new_session(None, SessionSpec::default());
        env.sessions
            .iter_mut()
            .find(|session| session.id == id)
            .ok_or("missing session")?
            .tabs
            .add_terminal(TerminalId(7));
        env.toggle_session_attention(id);
        assert!(rules.update(&EventKind::EnvironmentOpened {
            environment: Box::new(env.clone())
        }));
        assert_eq!(rules.count(&items), 1);
        let mut settings = Settings::default();
        settings.attention.rules.finished.badge = Switch::Off;
        assert!(rules.update(&EventKind::SettingsChanged {
            settings: Box::new(settings.clone())
        }));
        assert_eq!(rules.count(&items), 0);
        env.toggle_session_attention(id);
        assert!(rules.update(&EventKind::EnvironmentChanged {
            environment: env.name.clone(),
            changes: vec![EnvironmentChange::Session {
                index: 0,
                session: env.session(id).ok_or("missing session")?.clone()
            }],
            answers: None
        }));
        assert_eq!(rules.count(&items), 1);
        settings.attention.badge = Switch::Off;
        assert!(rules.update(&EventKind::SettingsChanged {
            settings: Box::new(settings)
        }));
        assert_eq!(rules.count(&items), 0);
        Ok(())
    }
}
