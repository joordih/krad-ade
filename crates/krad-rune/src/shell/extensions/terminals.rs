use crate::features::editor::UtilityTab;
use crate::features::session::in_side_panel;
use crate::runtime::extensions::{TerminalRequest, TerminalSpot};
use crate::shell::Model;
use crate::ui::Load;
use crate::Page;
use krad_domain::{EnvironmentName, TerminalId};
use krad_extensions::api::TerminalHandle;
use rune::Tx;

#[derive(Default)]
pub(in crate::shell) struct Terminals {
    opening: Vec<Opening>,
    revealing: Option<Revealing>,
}

struct Opening {
    handle: TerminalHandle,
    environment: EnvironmentName,
    spot: TerminalSpot,
    request: Load<TerminalId>,
}

struct Revealing {
    environment: EnvironmentName,
    terminal: TerminalId,
    spot: TerminalSpot,
}

impl Model {
    pub(super) fn open_extension_terminal(
        &mut self,
        handle: TerminalHandle,
        request: TerminalRequest,
        spot: TerminalSpot,
    ) {
        let environment = request.environment.clone();
        let is_shown = self
            .environment()
            .is_some_and(|env| env.id == environment.as_str());
        let project = self
            .group()
            .filter(|group| is_shown && group.root == request.root);
        let session = project
            .zip(self.selected())
            .and_then(|(group, index)| group.sessions.get(index)?.id);
        self.extension_terminals.opening.push(Opening {
            handle,
            environment,
            spot,
            request: self.bridge.open_extension_terminal(request, session),
        });
    }

    pub(super) fn poll_extension_terminals(&mut self, tx: &mut Tx) -> bool {
        let mut is_changed = false;
        for mut opening in std::mem::take(&mut self.extension_terminals.opening) {
            opening.request.poll(tx);
            match opening.request {
                Load::Pending(_) => self.extension_terminals.opening.push(opening),
                Load::Ready(terminal) => {
                    self.extensions
                        .terminal_opened(opening.handle, Ok(terminal));
                    self.extension_terminals.revealing = Some(Revealing {
                        environment: opening.environment,
                        terminal,
                        spot: opening.spot,
                    });
                    is_changed = true;
                }
                Load::Failed(reason) => {
                    self.extensions
                        .terminal_opened(opening.handle, Err(&reason));
                }
                Load::Idle => {}
            }
        }
        self.reveal_extension_terminal() | is_changed
    }

    fn reveal_extension_terminal(&mut self) -> bool {
        let Some(revealing) = self.extension_terminals.revealing.take() else {
            return false;
        };
        let is_shown = self
            .environment()
            .is_some_and(|env| env.id == revealing.environment.as_str());
        if !is_shown {
            return false;
        }
        let Revealing {
            environment,
            terminal,
            spot,
        } = revealing;
        if spot == TerminalSpot::Utilities && self.page == Page::Editor {
            let is_here = self.shell_session().is_some_and(|session| {
                let mut panes = session.panes.iter();
                panes.any(|pane| pane.id == terminal)
            });
            if is_here {
                self.detail.end_editor_split();
                self.detail.editor_shell = Some(terminal);
                self.editor.set_utility_tab(UtilityTab::Terminal);
                return true;
            }
        }
        if !self.show_extension_tab(&environment, terminal) {
            self.extension_terminals.revealing = Some(Revealing {
                environment,
                terminal,
                spot,
            });
            return false;
        }
        let is_aside = self.tab_session().is_some_and(|session| {
            let mut panes = session.panes.iter();
            let index = panes.position(|pane| pane.id == terminal);
            index.is_some_and(|index| in_side_panel(session, index))
        });
        if is_aside {
            self.detail.show_shell(terminal);
        }
        self.detail.terminal.focus_agent(terminal);
        true
    }
}
