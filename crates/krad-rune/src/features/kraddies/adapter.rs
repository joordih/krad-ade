use super::Action;
use futures::{FutureExt, StreamExt};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{EnvironmentData, EnvironmentName, KraddieId};
use krad_protocol::{
    Command, EventKind, Feed, KraddieCommand, KraddieState, KraddiesSnapshot, OwnedDigests, Reply,
    Scope,
};
use std::time::Duration;

const BATCH: usize = 256;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const STOPPED: &str = "The runtime stopped while watching Kraddies.";
const UNCONFIRMED: &str = "The runtime did not confirm the request.";
const NO_WORKSPACE: &str = "Open a workspace to chat with a Kraddie.";
const NO_KRADDIE: &str = "That Kraddie is no longer saved.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Update {
    Loaded(Box<KraddiesSnapshot>),
    Failed(String),
    Refused {
        action: Action,
        message: String,
    },
    ChatOpened {
        kraddie: KraddieId,
        environment: EnvironmentName,
    },
}

pub(crate) struct Watch {
    feed: Feeds,
    kraddies: KraddiesSnapshot,
}

pub(crate) fn watch(client: &InProcess) -> Watch {
    Watch {
        feed: client.subscribe(None),
        kraddies: KraddiesSnapshot::default(),
    }
}

impl Watch {
    pub(crate) fn poll(&mut self) -> Result<Vec<Update>, String> {
        let mut updates = Vec::new();
        let mut changed = false;
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.to_owned()),
                Some(Some(Feed::Snapshot(snapshot))) => {
                    self.kraddies = *snapshot.kraddies;
                    changed = true;
                }
                Some(Some(Feed::Event(event))) => match fold(&mut self.kraddies, event.kind) {
                    Folded::Changed => changed = true,
                    Folded::Failed(message) => updates.push(Update::Failed(message)),
                    Folded::Ignored => {}
                },
            }
        }
        if changed {
            updates.insert(0, Update::Loaded(Box::new(self.kraddies.clone())));
        }
        Ok(updates)
    }
}

enum Folded {
    Changed,
    Failed(String),
    Ignored,
}

fn fold(kraddies: &mut KraddiesSnapshot, kind: EventKind) -> Folded {
    match kind {
        EventKind::KraddieChanged { kraddie } => {
            changed(kraddies, *kraddie);
            Folded::Changed
        }
        EventKind::KraddieRemoved { kraddie } => {
            kraddies.kraddies.retain(|state| state.id() != kraddie);
            Folded::Changed
        }
        EventKind::DigestsChanged(owned) => {
            digests(kraddies, owned);
            Folded::Changed
        }
        EventKind::KraddieNotSaved { error } => Folded::Failed(error),
        EventKind::KraddieRunFailed { task, reason } => Folded::Failed(format!("{task}: {reason}")),
        _ => Folded::Ignored,
    }
}

fn changed(kraddies: &mut KraddiesSnapshot, state: KraddieState) {
    let id = state.id();
    kraddies.kraddies.retain(|known| known.id() != id);
    kraddies.kraddies.push(state);
}

fn digests(kraddies: &mut KraddiesSnapshot, owned: OwnedDigests) {
    match kraddies
        .digests
        .iter_mut()
        .find(|known| known.owner == owned.owner)
    {
        Some(known) => *known = owned,
        None => kraddies.digests.push(owned),
    }
}

pub(crate) fn run(client: &InProcess, action: Action) -> Option<Update> {
    let outcome = match action.clone() {
        Action::OpenChat(kraddie) => open_chat(client, kraddie).map(Some),
        other => command(other).map_or(Ok(None), |command| send(client, command).map(|()| None)),
    };
    outcome.unwrap_or_else(|message| Some(Update::Refused { action, message }))
}

fn command(action: Action) -> Option<KraddieCommand> {
    Some(match action {
        Action::OpenChat(_) => return None,
        Action::RunRounds(kraddie) => KraddieCommand::RunRounds { kraddie },
        Action::SwitchAutomation { automation, switch } => {
            KraddieCommand::SwitchAutomation { automation, switch }
        }
        Action::RunAutomation(automation) => KraddieCommand::Run {
            automation,
            prompt: None,
        },
        Action::ForgetMemory { kraddie, line } => KraddieCommand::ForgetMemory { kraddie, line },
        Action::SaveCompass { kraddie, compass } => KraddieCommand::SetCompass { kraddie, compass },
        Action::SaveKraddie { kraddie, replaced } => KraddieCommand::Save { kraddie, replaced },
        Action::CreateAutomation {
            kraddie,
            automation,
        } => KraddieCommand::SaveAutomation {
            kraddie,
            automation,
            previous: None,
        },
    })
}

fn send(client: &InProcess, command: KraddieCommand) -> Result<(), String> {
    let handle = client.handle();
    match handle
        .send(handle.next_request(), Command::Kraddie(command))
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?
    {
        Reply::Accepted => Ok(()),
        Reply::Refused { message, .. } => Err(message),
    }
}

fn open_chat(client: &InProcess, kraddie: KraddieId) -> Result<Update, String> {
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(REPLY_TIMEOUT)
        .map_err(|_| UNCONFIRMED)?;
    let state = snapshot
        .kraddies
        .kraddies
        .iter()
        .find(|state| state.id() == kraddie)
        .ok_or(NO_KRADDIE)?;
    let environment = chat_environment(state, &snapshot.environments).ok_or(NO_WORKSPACE)?;
    send(
        client,
        KraddieCommand::OpenChat {
            kraddie: kraddie.clone(),
            environment: environment.clone(),
        },
    )?;
    Ok(Update::ChatOpened {
        kraddie,
        environment,
    })
}

fn chat_environment(
    state: &KraddieState,
    environments: &[EnvironmentData],
) -> Option<EnvironmentName> {
    let own = state
        .kraddie
        .workspace
        .as_ref()
        .map(|workspace| &workspace.environment)
        .filter(|name| environments.iter().any(|env| env.name == **name));
    own.or_else(|| {
        environments
            .iter()
            .find(|env| env.host.is_local())
            .or_else(|| environments.first())
            .map(|env| &env.name)
    })
    .cloned()
}

#[cfg(test)]
#[path = "../../../tests/flows/kraddies_adapter/suite.rs"]
mod tests;
