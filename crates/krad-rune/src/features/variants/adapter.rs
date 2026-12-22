use futures::{FutureExt, StreamExt};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{EnvironmentChange, EnvironmentData, GroupId, TerminalGroup, VariantRuns};
use krad_protocol::{Command, EventKind, Feed, Reply, VariantCommand};
use std::{path::PathBuf, time::Duration};

const BATCH: usize = 256;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const STOPPED: &str = "The runtime stopped while watching variant runs.";
const UNCONFIRMED: &str = "The runtime did not confirm the request.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ticket(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) ticket: Ticket,
    pub(crate) command: VariantCommand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) id: GroupId,
    pub(crate) name: String,
    pub(crate) root: PathBuf,
}

impl From<&TerminalGroup> for Target {
    fn from(group: &TerminalGroup) -> Self {
        Self {
            id: group.id,
            name: group.name.clone(),
            root: group.root.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mirror {
    pub(crate) environment: String,
    pub(crate) groups: Vec<Target>,
    pub(crate) runs: VariantRuns,
}

impl From<EnvironmentData> for Mirror {
    fn from(data: EnvironmentData) -> Self {
        Self {
            environment: data.name.as_str().to_owned(),
            groups: data.groups.iter().map(Target::from).collect(),
            runs: data.variant_runs,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Runs(VariantRuns),
    Group { index: usize, group: Target },
    GroupRemoved(GroupId),
}

impl Mirror {
    pub(crate) fn change(&mut self, change: Change) -> Option<Target> {
        match change {
            Change::Runs(runs) => self.runs = runs,
            Change::Group { index, group } => {
                if let Some(kept) = self.groups.iter_mut().find(|kept| kept.id == group.id) {
                    *kept = group;
                } else {
                    let at = index.min(self.groups.len());
                    self.groups.insert(at, group);
                }
            }
            Change::GroupRemoved(id) => {
                let index = self.groups.iter().position(|group| group.id == id)?;
                return Some(self.groups.remove(index));
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Update {
    Loaded(Vec<Mirror>),
    Opened(Box<Mirror>),
    Closed(String),
    Changed {
        environment: String,
        changes: Vec<Change>,
    },
    Tasks {
        ticket: Ticket,
        result: Result<Vec<krad_domain::ProjectTask>, String>,
    },
    Answered {
        ticket: Ticket,
        result: Result<(), String>,
    },
}

pub(crate) struct Watch {
    feed: Feeds,
    tasks: Option<super::tasks::Pending>,
}

pub(crate) fn watch(client: &InProcess) -> Watch {
    Watch {
        feed: client.subscribe(None),
        tasks: None,
    }
}

impl Watch {
    pub(crate) fn tasks(&mut self, client: &InProcess, query: super::TaskQuery) {
        self.tasks = Some(super::tasks::Pending::new(client, query));
    }

    pub(crate) fn poll(&mut self) -> Result<Vec<Update>, String> {
        let mut updates = Vec::new();
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.to_owned()),
                Some(Some(Feed::Snapshot(snapshot))) => updates.push(Update::Loaded(
                    snapshot
                        .environments
                        .into_iter()
                        .map(Mirror::from)
                        .collect(),
                )),
                Some(Some(Feed::Event(event))) => updates.extend(update_of(event.kind)),
            }
        }
        if let Some(update) = self.tasks.as_mut().and_then(super::tasks::Pending::poll) {
            self.tasks = None;
            updates.push(update);
        }
        Ok(updates)
    }
}

fn change_of(change: EnvironmentChange) -> Option<Change> {
    match change {
        EnvironmentChange::VariantRuns { runs } => Some(Change::Runs(runs)),
        EnvironmentChange::Group { index, group } => Some(Change::Group {
            index,
            group: Target::from(&group),
        }),
        EnvironmentChange::GroupRemoved { id } => Some(Change::GroupRemoved(id)),
        _ => None,
    }
}

fn update_of(kind: EventKind) -> Option<Update> {
    match kind {
        EventKind::EnvironmentOpened { environment } => {
            Some(Update::Opened(Box::new(Mirror::from(*environment))))
        }
        EventKind::EnvironmentClosed { environment } => {
            Some(Update::Closed(environment.as_str().to_owned()))
        }
        EventKind::EnvironmentChanged {
            environment,
            changes,
            ..
        } => {
            let changes: Vec<Change> = changes.into_iter().filter_map(change_of).collect();
            (!changes.is_empty()).then(|| Update::Changed {
                environment: environment.as_str().to_owned(),
                changes,
            })
        }
        _ => None,
    }
}

pub(crate) fn run(client: &InProcess, request: Request) -> Update {
    let Request { ticket, command } = request;
    let handle = client.handle();
    let result = match handle
        .send(handle.next_request(), Command::Variant(command))
        .wait_timeout(REPLY_TIMEOUT)
    {
        Ok(Reply::Accepted) => Ok(()),
        Ok(Reply::Refused { message, .. }) => Err(message),
        Err(_) => Err(UNCONFIRMED.to_owned()),
    };
    Update::Answered { ticket, result }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{
        AgentPreset, EnvironmentName, RuntimeState, VariantId, VariantRemoval, VariantRunId,
        VariantSpec, VariantStatus, VariantWorktree, VariantsOrder, WinnerOutcome,
    };
    use krad_protocol::VariantAct;
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::time::{Instant, UNIX_EPOCH};

    const SETTLE: Duration = Duration::from_secs(3);
    const NAME: &str = "workspace";
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn environment() -> EnvironmentData {
        let mut data = EnvironmentData::empty(EnvironmentName::new(NAME.to_owned()));
        data.groups.push(TerminalGroup {
            id: GroupId(1),
            name: "project".to_owned(),
            root: PathBuf::from("/project"),
            worktree: None,
            activation: krad_domain::GroupActivation::default(),
        });
        let spec = VariantSpec::new(AgentPreset::ClaudeCode, None, None);
        let order = VariantsOrder {
            prompt: "Fix the login".to_owned(),
            variants: vec![spec; 2],
            test: None,
        };
        let started =
            data.variant_runs
                .start(GroupId(1), PathBuf::from("/project"), order, UNIX_EPOCH);
        assert!(started.is_ok());
        if let Some(winner) = started
            .ok()
            .and_then(|id| data.variant_runs.run_mut(id))
            .and_then(|run| run.variant_mut(VariantId(1)))
        {
            winner.status = VariantStatus::Finished;
            winner.worktree = Some(VariantWorktree {
                path: PathBuf::from("/project.worktrees/variants-1-1"),
                branch: "variants-1-1".to_owned(),
                group: GroupId(11),
            });
        }
        data
    }

    fn client() -> Result<InProcess, Box<dyn std::error::Error>> {
        let mut setup = RuntimeSetup::default();
        setup.environments.state = RuntimeState {
            environments: vec![environment()],
            ..RuntimeState::default()
        };
        Ok(InProcess::new(Runtime::start(setup)?))
    }

    fn drain(client: &InProcess, watch: &mut Watch) -> Result<Vec<Update>, String> {
        client
            .handle()
            .settle()
            .wait_timeout(SETTLE)
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + SETTLE;
        let mut updates = Vec::new();
        while updates.is_empty() && Instant::now() < deadline {
            updates = watch.poll()?;
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(updates)
    }

    fn request(ticket: u64, act: VariantAct) -> Request {
        Request {
            ticket: Ticket(ticket),
            command: VariantCommand {
                environment: EnvironmentName::new(NAME.to_owned()),
                act,
            },
        }
    }

    #[test]
    fn the_snapshot_mirrors_runs_and_groups_and_a_pick_comes_back_as_a_decision() -> TestResult {
        let client = client()?;
        let mut watch = watch(&client);
        let loaded = drain(&client, &mut watch)?;
        let Some(Update::Loaded(mirrors)) = loaded.first() else {
            return Err("missing snapshot".into());
        };
        let mirror = mirrors.first().ok_or("missing environment")?;
        assert_eq!(mirror.environment, NAME);
        assert_eq!(
            mirror.groups.first().map(|group| group.id),
            Some(GroupId(1))
        );
        assert_eq!(mirror.runs.all().len(), 1);

        let pick = VariantAct::Pick {
            run: VariantRunId(1),
            winner: VariantId(1),
            outcome: WinnerOutcome::KeepWorktree,
            removal: VariantRemoval::OnlyIfSettled,
        };
        assert_eq!(
            run(&client, request(7, pick.clone())),
            Update::Answered {
                ticket: Ticket(7),
                result: Ok(()),
            }
        );
        let heard = drain(&client, &mut watch)?;
        let decided = heard.iter().any(|update| match update {
            Update::Changed {
                environment,
                changes,
            } => {
                environment == NAME
                    && changes.iter().any(|change| {
                        matches!(change, Change::Runs(runs)
                        if runs.run(VariantRunId(1)).is_some_and(|found| found.decision.is_some()))
                    })
            }
            _ => false,
        });
        assert!(decided);

        let Update::Answered { ticket, result } = run(&client, request(8, pick)) else {
            return Err("no answer".into());
        };
        assert_eq!(ticket, Ticket(8));
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn refusals_carry_the_runtime_message() -> TestResult {
        let client = client()?;
        let start = VariantAct::Run {
            group: GroupId(1),
            order: Box::new(VariantsOrder::new(
                "Fix the login",
                vec![VariantSpec::new(AgentPreset::ClaudeCode, None, None); 2],
                None,
            )?),
        };
        let Update::Answered { result, .. } = run(&client, request(1, start)) else {
            return Err("no answer".into());
        };
        assert!(result.is_err());
        let unknown = Request {
            ticket: Ticket(2),
            command: VariantCommand {
                environment: EnvironmentName::new("elsewhere".to_owned()),
                act: VariantAct::CheckWorktrees,
            },
        };
        let Update::Answered { result, .. } = run(&client, unknown) else {
            return Err("no answer".into());
        };
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn group_changes_replace_insert_and_remove_targets() {
        let target = |id: u64, name: &str| Target {
            id: GroupId(id),
            name: name.to_owned(),
            root: PathBuf::from(format!("/{name}")),
        };
        let mut mirror = Mirror {
            environment: NAME.to_owned(),
            groups: vec![target(1, "one")],
            runs: krad_domain::VariantRuns::default(),
        };
        mirror.change(Change::Group {
            index: 9,
            group: target(2, "two"),
        });
        mirror.change(Change::Group {
            index: 0,
            group: target(1, "renamed"),
        });
        mirror.change(Change::GroupRemoved(GroupId(2)));
        assert_eq!(mirror.groups, vec![target(1, "renamed")]);
    }
}
