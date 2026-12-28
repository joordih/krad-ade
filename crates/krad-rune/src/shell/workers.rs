use super::{Load, Model};
use crate::{features::chat::WorkerTarget, Page};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    environment: usize,
    group: usize,
    session: usize,
    pane: Option<usize>,
}

impl Model {
    fn active_environment(&self) -> Option<usize> {
        match &self.profile {
            Load::Ready(profile) => Some(profile.active),
            _ => None,
        }
    }

    pub(crate) fn open_worker(&mut self, target: &WorkerTarget) {
        let Some(place) = self.worker_place(target) else {
            return;
        };
        if self.active_environment() != Some(place.environment) {
            self.select_environment(place.environment);
        }
        self.open_in_group(place.group, place.session);
        if let Some(pane) = place.pane {
            self.detail.select_pane(pane);
        }
    }

    pub(crate) fn show_worker(&mut self, target: &WorkerTarget) {
        if self.page != Page::Session || !self.open_subagent(&target.chat) {
            self.open_worker(target);
        }
    }

    fn worker_place(&self, target: &WorkerTarget) -> Option<Place> {
        let Load::Ready(profile) = &self.profile else {
            return None;
        };
        let (environment, found) = profile
            .environments
            .iter()
            .enumerate()
            .find(|(_, env)| env.id == target.chat.environment.as_str())?;
        let groups = found.groups.iter().enumerate();
        groups
            .flat_map(|(group, found)| {
                found
                    .sessions
                    .iter()
                    .enumerate()
                    .map(move |(session, candidate)| (group, session, candidate))
            })
            .find_map(|(group, session, candidate)| {
                let pane = candidate
                    .panes
                    .iter()
                    .position(|pane| pane.id == target.chat.terminal);
                (pane.is_some() || candidate.id == Some(target.session)).then_some(Place {
                    environment,
                    group,
                    session,
                    pane,
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Load, Model};
    use crate::{
        features::chat::{view_with_meta, Meta, WorkerInfo, WorkerKind, WorkerTarget},
        runtime::profile::{Environment, Group, Pane, Profile, Session},
        test_support::press,
        Page, State,
    };
    use krad_domain::{EnvironmentName, NodeKind, SessionId, TerminalId};
    use krad_protocol::AgentRef;
    use rune::{Env, Runtime};

    const HOME: &str = "main";
    const SERVER: &str = "server";
    const SESSION: SessionId = SessionId(7);

    fn target(environment: &str, session: SessionId, terminal: u64) -> WorkerTarget {
        WorkerTarget {
            session,
            chat: AgentRef {
                environment: EnvironmentName::new(environment.into()),
                terminal: TerminalId(terminal),
            },
        }
    }

    fn pane(id: u64, kind: NodeKind) -> Pane {
        Pane {
            text_scale: krad_domain::TextScale::default(),
            id: TerminalId(id),
            cloud: false,
            title: String::new(),
            kind,
            lines: std::sync::Arc::default(),
            file: None,
            transcript: None,
            extension: None,
        }
    }

    fn profile() -> Profile {
        let lead = Session {
            id: Some(SessionId(1)),
            panes: vec![pane(1, NodeKind::Chat)],
            ..Session::default()
        };
        let worker = Session {
            id: Some(SESSION),
            panes: vec![pane(11, NodeKind::Terminal), pane(12, NodeKind::Chat)],
            ..Session::default()
        };
        Profile {
            environments: vec![Environment {
                id: HOME.into(),
                local: true,
                groups: vec![
                    Group {
                        sessions: vec![lead],
                        ..Group::default()
                    },
                    Group {
                        sessions: vec![Session::default(), worker],
                        ..Group::default()
                    },
                ],
                ..Environment::default()
            }],
            ..Profile::default()
        }
    }

    fn home(page: Page) -> Model {
        Model {
            page,
            profile: Load::Ready(profile()),
            session: Some(0),
            ..Model::default()
        }
    }

    fn shown(model: &Model) -> Option<(usize, usize, Option<usize>)> {
        let session = model.group()?.sessions.get(model.selected()?)?;
        Some((model.group, model.selected()?, model.detail.active(session)))
    }

    fn worker() -> WorkerInfo {
        WorkerInfo {
            target: target(HOME, SESSION, 12),
            name: "theme tokens".into(),
            status: "Working".into(),
            harness: "Codex".into(),
            kind: WorkerKind::Running,
        }
    }

    #[test]
    fn a_worker_row_opens_its_session_on_its_chat_pane() {
        let state = State {
            home: home(Page::Session),
            ..State::default()
        };
        let mut rt = Runtime::new(
            state,
            |s, _| {
                let workers = [worker()];
                let meta = Meta {
                    workers: &workers,
                    ..Meta::default()
                };
                view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
            },
            (800., 600.),
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        press(&mut rt, "chat-worker-0");
        assert_eq!(shown(&rt.state.home), Some((1, 1, Some(1))));
    }

    #[test]
    fn a_worker_is_found_by_its_session_before_its_pane_is_known() {
        let mut model = home(Page::Editor);
        model.open_worker(&target(HOME, SESSION, 99));
        assert_eq!(model.page, Page::Session);
        assert_eq!(shown(&model), Some((1, 1, Some(1))));
    }

    #[test]
    fn a_worker_missing_from_the_profile_changes_nothing() {
        let mut model = home(Page::Editor);
        model.open_worker(&target(HOME, SessionId(42), 99));
        assert_eq!(model.page, Page::Editor);
        assert_eq!(model.group, 0);
        assert_eq!(model.session, Some(0));
    }

    #[test]
    fn a_worker_of_another_environment_opens_over_there() {
        let mut model = home(Page::Session);
        if let Load::Ready(profile) = &mut model.profile {
            let mut server = profile.environments[0].clone();
            server.id = SERVER.into();
            profile.environments.push(server);
        }
        model.open_worker(&target(SERVER, SESSION, 12));
        assert_eq!(model.active_environment(), Some(1));
        assert_eq!(shown(&model), Some((1, 1, Some(1))));
        model.open_worker(&target("gone", SESSION, 12));
        assert_eq!(model.active_environment(), Some(1));
    }
}
