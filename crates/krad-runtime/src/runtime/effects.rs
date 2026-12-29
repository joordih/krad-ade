use krad_domain::{EnvironmentName, EventRecord};
use krad_protocol::{AgentRef, EventKind, HostState, TerminalSummary};

use crate::runtime::terminals::agent_states::{heard, Heard};

#[derive(Debug)]
pub(super) enum Effect {
    Agent(AgentRef, Heard),
    App(EventRecord),
    TerminalEnded(TerminalSummary),
    HostConnected(EnvironmentName),
}

#[derive(Debug, Default)]
pub(super) struct EffectQueue {
    items: Vec<Effect>,
}

impl EffectQueue {
    pub(super) fn collect(events: &[EventKind]) -> Self {
        let mut queue = Self::default();
        queue.extend_from(events);
        queue
    }

    pub(super) fn extend_from(&mut self, events: &[EventKind]) {
        for event in events {
            if let Some((agent, heard)) = heard(event) {
                self.items.push(Effect::Agent(agent, heard));
            }
            match event {
                EventKind::AppEvent(record) => {
                    self.items.push(Effect::App(record.clone()));
                }
                EventKind::TerminalEnded(summary) => {
                    self.items.push(Effect::TerminalEnded(summary.clone()));
                }
                EventKind::HostChanged {
                    environment,
                    state: HostState::Connected { .. },
                } => {
                    self.items.push(Effect::HostConnected(environment.clone()));
                }
                _ => {}
            }
        }
    }

    pub(super) fn take_agents(&mut self) -> Vec<(AgentRef, Heard)> {
        let mut out = Vec::new();
        self.items.retain_mut(|effect| {
            if let Effect::Agent(agent, heard) = effect {
                out.push((agent.clone(), std::mem::replace(heard, Heard::ChatTurn)));
                false
            } else {
                true
            }
        });
        out
    }

    pub(super) fn take_apps(&mut self) -> Vec<EventRecord> {
        let mut out = Vec::new();
        let kept = std::mem::take(&mut self.items);
        for effect in kept {
            match effect {
                Effect::App(record) => out.push(record),
                other => self.items.push(other),
            }
        }
        out
    }

    pub(super) fn take_ended_terminals(&mut self) -> Vec<TerminalSummary> {
        let mut out = Vec::new();
        let kept = std::mem::take(&mut self.items);
        for effect in kept {
            match effect {
                Effect::TerminalEnded(summary) => out.push(summary),
                other => self.items.push(other),
            }
        }
        out
    }

    pub(super) fn take_connected_hosts(&mut self) -> Vec<EnvironmentName> {
        let mut out = Vec::new();
        let kept = std::mem::take(&mut self.items);
        for effect in kept {
            match effect {
                Effect::HostConnected(environment) => out.push(environment),
                other => self.items.push(other),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AppEvent, HostPlatform, ProcessRun, TerminalId, VariantRunId};
    use krad_protocol::LoginEnv;
    use std::time::SystemTime;

    #[test]
    fn collects_and_drains_distinct_effect_classes_in_one_pass() {
        let env = EnvironmentName::new("main".to_owned());
        let terminal = AgentRef {
            environment: env.clone(),
            terminal: TerminalId(1),
        };
        let events = vec![
            EventKind::TerminalEnded(TerminalSummary {
                terminal: terminal.clone(),
                run: ProcessRun::Exited { code: Some(0) },
                program: Vec::new(),
            }),
            EventKind::HostChanged {
                environment: env.clone(),
                state: HostState::Disconnected,
            },
            EventKind::HostChanged {
                environment: env.clone(),
                state: HostState::Connected {
                    platform: HostPlatform::LinuxX86_64,
                    home: None,
                    login_env: LoginEnv::default(),
                },
            },
            EventKind::AppEvent(EventRecord::new(
                SystemTime::UNIX_EPOCH,
                env.clone(),
                None,
                AppEvent::VariantsFinished {
                    run: VariantRunId(1),
                },
            )),
        ];

        let mut queue = EffectQueue::collect(&events);
        assert_eq!(queue.take_agents().len(), 1);
        assert_eq!(queue.take_apps().len(), 1);
        assert_eq!(queue.take_ended_terminals().len(), 1);
        assert_eq!(queue.take_connected_hosts(), vec![env]);
    }
}
