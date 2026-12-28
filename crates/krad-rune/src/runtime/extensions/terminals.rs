use super::{Effect, Host, SlotKey};
use crate::ui::plain_text::plain_title;
use krad_domain::{is_rooted, EnvironmentName, ExtensionId, TerminalId};
use krad_extensions::api::limits::MAX_TERMINALS_PER_EXTENSION;
use krad_extensions::api::protocol::{
    OpenTerminal, OpenTerminalParams, SendTerminalParams, TerminalCommand, TerminalZone,
};
use krad_extensions::api::TerminalHandle;
use krad_extensions::program::CallId;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

const OUTSIDE: &str = "the folder is outside the workspace's projects and the extension";
const NO_PROJECT: &str = "open a project to run a terminal in it";
const TOO_MANY: &str = "the extension has opened as many terminals as it may";
const IN_VIEW: &str = "this version of the app does not offer terminals inside a view yet";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TerminalSpot {
    Session,
    Utilities,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TerminalRequest {
    pub(crate) environment: EnvironmentName,
    pub(crate) root: PathBuf,
    pub(crate) cwd: PathBuf,
    pub(crate) title: String,
    pub(crate) command: Option<TerminalCommand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    Opening,
    Opened(TerminalId),
    Listed(TerminalId),
}

#[derive(Debug)]
struct Owned {
    owner: SlotKey,
    environment: EnvironmentName,
    call: Option<CallId>,
    life: Life,
}

#[derive(Debug, Default)]
pub(super) struct Terminals {
    owned: BTreeMap<u64, Owned>,
    last: u64,
}

impl Terminals {
    fn count(&self, key: &SlotKey) -> usize {
        let owned = self.owned.values();
        owned.filter(|owned| owned.owner == *key).count()
    }

    fn of(&self, key: &SlotKey, handle: TerminalHandle) -> Option<(&EnvironmentName, TerminalId)> {
        let owned = self.owned.get(&handle.0)?;
        match owned.life {
            Life::Opened(terminal) | Life::Listed(terminal) if owned.owner == *key => {
                Some((&owned.environment, terminal))
            }
            _ => None,
        }
    }

    pub(super) fn handle_of(
        &self,
        extension: &ExtensionId,
        terminal: TerminalId,
    ) -> Option<TerminalHandle> {
        let mut owned = self.owned.iter();
        let (handle, _) = owned.find(|(_, owned)| {
            let is_same =
                matches!(owned.life, Life::Opened(id) | Life::Listed(id) if id == terminal);
            is_same && owned.owner.extension == *extension
        })?;
        Some(TerminalHandle(*handle))
    }

    pub(super) fn forget(&mut self, key: &SlotKey) {
        self.owned.retain(|_, owned| owned.owner != *key);
    }
}

fn contained(cwd: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    if cwd.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    let resolved = if is_rooted(cwd) {
        cwd.to_owned()
    } else {
        roots.first()?.join(cwd)
    };
    let is_inside = roots.iter().any(|root| resolved.starts_with(root));
    is_inside.then_some(resolved)
}

impl Host {
    fn terminal_request(
        &self,
        key: &SlotKey,
        params: OpenTerminalParams,
    ) -> Result<TerminalRequest, &'static str> {
        let place = match &key.environment {
            Some(name) => self.world.place(name),
            None => self.world.active_place(),
        };
        let place = place.ok_or(NO_PROJECT)?;
        let is_shown = self.world.active.as_ref() == Some(&place.name);
        let selected = self.world.active_root.clone().filter(|_| is_shown);
        let mut roots: Vec<PathBuf> = selected.into_iter().collect();
        for group in &place.groups {
            if !roots.contains(&group.root) {
                roots.push(group.root.clone());
            }
        }
        let main = roots.first().cloned().ok_or(NO_PROJECT)?;
        let projects = roots.len();
        roots.extend(
            self.folder(&key.extension)
                .filter(|_| place.host.is_local()),
        );
        let cwd = match &params.cwd {
            Some(cwd) => contained(cwd, &roots).ok_or(OUTSIDE)?,
            None => main.clone(),
        };
        let root = roots[..projects]
            .iter()
            .filter(|root| cwd.starts_with(root))
            .max_by_key(|root| root.components().count())
            .map_or(main, PathBuf::clone);
        Ok(TerminalRequest {
            environment: place.name.clone(),
            root,
            cwd,
            title: plain_title(&params.title),
            command: params.command,
        })
    }

    pub(super) fn open_terminal(
        &mut self,
        key: &SlotKey,
        id: CallId,
        params: OpenTerminalParams,
    ) -> Result<(), (CallId, &'static str)> {
        let spot = match params.zone {
            TerminalZone::Session => TerminalSpot::Session,
            TerminalZone::Utilities => TerminalSpot::Utilities,
            TerminalZone::View => return Err((id, IN_VIEW)),
        };
        if self.terminals.count(key) >= MAX_TERMINALS_PER_EXTENSION {
            return Err((id, TOO_MANY));
        }
        let request = match self.terminal_request(key, params) {
            Ok(request) => request,
            Err(reason) => return Err((id, reason)),
        };
        self.terminals.last += 1;
        let handle = TerminalHandle(self.terminals.last);
        let owned = Owned {
            owner: key.clone(),
            environment: request.environment.clone(),
            call: Some(id),
            life: Life::Opening,
        };
        self.terminals.owned.insert(handle.0, owned);
        self.effects.push(Effect::OpenTerminal {
            handle,
            request: Box::new(request),
            spot,
        });
        Ok(())
    }

    pub(crate) fn terminal_opened(
        &mut self,
        handle: TerminalHandle,
        opened: Result<TerminalId, &str>,
    ) {
        let Some(owned) = self.terminals.owned.get_mut(&handle.0) else {
            return;
        };
        let key = owned.owner.clone();
        let call = owned.call.take();
        match opened {
            Ok(terminal) => {
                owned.life = Life::Opened(terminal);
                if let Some(call) = call {
                    self.answer::<OpenTerminal>(&key, call, &handle);
                }
            }
            Err(reason) => {
                self.terminals.owned.remove(&handle.0);
                if let Some(call) = call {
                    self.refuse(&key, call, reason);
                }
            }
        }
    }

    pub(super) fn send_terminal(&mut self, key: &SlotKey, params: SendTerminalParams) {
        let Some((environment, terminal)) = self.terminals.of(key, params.terminal) else {
            tracing::debug!(extension = %key.extension, "that terminal is not the extension's");
            return;
        };
        self.effects.push(Effect::WriteTerminal {
            environment: environment.clone(),
            terminal,
            text: params.text,
        });
    }

    pub(super) fn settle_terminals(&mut self) {
        let world = &self.world;
        self.terminals.owned.retain(|_, owned| {
            let (Life::Opened(terminal) | Life::Listed(terminal)) = owned.life else {
                return true;
            };
            let place = world.place(&owned.environment);
            let is_listed = place.is_some_and(|place| place.terminals.contains(&terminal));
            if is_listed {
                owned.life = Life::Listed(terminal);
            }
            is_listed || matches!(owned.life, Life::Opened(_))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Vec<PathBuf> {
        vec![PathBuf::from("/work/shop"), PathBuf::from("/ext/docker")]
    }

    fn inside(cwd: &str) -> Option<PathBuf> {
        contained(Path::new(cwd), &roots())
    }

    #[test]
    fn a_folder_of_a_project_or_the_extension_is_allowed() {
        assert_eq!(inside("/work/shop/api"), Some("/work/shop/api".into()));
        assert_eq!(inside("/ext/docker"), Some("/ext/docker".into()));
        assert_eq!(inside("web"), Some("/work/shop/web".into()));
    }

    #[test]
    fn folders_elsewhere_or_climbing_out_are_refused() {
        for cwd in ["/etc", "/work/shop/../secrets", "../x", "/work/shopping"] {
            assert_eq!(inside(cwd), None, "{cwd}");
        }
        assert_eq!(contained(Path::new("web"), &[]), None);
    }
}
