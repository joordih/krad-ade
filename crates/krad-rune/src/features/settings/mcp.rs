mod form;

use super::{card, divider, edit_settings, Model};
use crate::{
    ui::{
        widgets::{button, label, strip, switch, BAD, MUTED, SUB, WHITE},
        Load,
    },
    State,
};
use form::Form;
use krad_domain::{McpSecretKey, McpServer, McpServerState, McpSettings, Settings};
use rune::{col, El, Tx};

const EMPTY: &str = "No servers yet.";
const SECRETS_NOTE: &str = "Secret values are kept in the system keyring, or in the configuration folder when there is none. They are never written to settings.json.";

#[derive(Default)]
pub(crate) struct Servers {
    form: Option<Form>,
    storing: Load<()>,
    adding: Option<McpServer>,
    forgetting: Load<()>,
}

impl Servers {
    pub(super) fn close_form(&mut self) {
        if self.adding.is_none() {
            self.form = None;
        }
    }

    pub(super) fn forget_orphans(&mut self, before: &McpSettings, after: &McpSettings) {
        let orphans = orphans(before, after);
        if !orphans.is_empty() {
            self.forgetting.start(move || {
                orphans
                    .iter()
                    .try_for_each(krad_store::delete_mcp_secret)
                    .map_err(|error| error.to_string())
            });
        }
    }
}

fn orphans(before: &McpSettings, after: &McpSettings) -> Vec<McpSecretKey> {
    let kept: Vec<McpSecretKey> = after
        .servers
        .iter()
        .flat_map(McpServer::secret_keys)
        .collect();
    before
        .servers
        .iter()
        .flat_map(McpServer::secret_keys)
        .filter(|key| !kept.contains(key))
        .collect()
}

impl Model {
    pub(super) fn open_server_form(&mut self) {
        if self.editable() {
            self.mcp.form = Some(Form::default());
        }
    }

    pub(crate) fn poll_mcp(&mut self, tx: &mut Tx) -> bool {
        let mut changed = self.mcp.forgetting.poll(tx);
        if self.mcp.storing.poll(tx) {
            changed = true;
            match std::mem::take(&mut self.mcp.storing) {
                Load::Ready(()) => {
                    if let Some(server) = self.mcp.adding.take() {
                        self.add_server(server);
                    }
                }
                Load::Failed(problem) => {
                    self.mcp.adding = None;
                    self.refuse(problem);
                }
                pending => self.mcp.storing = pending,
            }
        }
        changed
    }

    fn refuse(&mut self, problem: String) {
        if let Some(form) = &mut self.mcp.form {
            form.problem = Some(problem);
        }
    }

    fn add_server(&mut self, server: McpServer) {
        if !self.editable() {
            return self.refuse("Settings are being saved. Try again.".into());
        }
        let mut added = Ok(());
        self.mutate(|settings| added = settings.mcp.add_server(server));
        match added {
            Ok(()) => self.mcp.form = None,
            Err(taken) => self.refuse(taken.to_string()),
        }
    }

    fn submit_server(&mut self) {
        if self.mcp.adding.is_some() || !self.editable() {
            return;
        }
        let Some(form) = &self.mcp.form else {
            return;
        };
        let ready = match form.ready() {
            Ok(ready) => ready,
            Err(problem) => return self.refuse(problem),
        };
        let name = &ready.server.name;
        if self.settings.mcp.servers.iter().any(|s| s.name == *name) {
            let taken = krad_domain::McpServerTaken(name.clone());
            return self.refuse(taken.to_string());
        }
        if ready.secrets.is_empty() {
            return self.add_server(ready.server);
        }
        let keys = ready.server.secret_keys();
        self.mcp.adding = Some(ready.server);
        self.mcp.storing.start(move || {
            keys.iter()
                .zip(&ready.secrets)
                .try_for_each(|(key, secret)| krad_store::write_mcp_secret(key, secret))
                .map_err(|error| error.to_string())
        });
    }
}

pub(crate) fn toggle_server(settings: &mut Settings, server: &McpServer) {
    settings.mcp.toggle_server(&server.name);
}

pub(super) fn action(key: impl Into<String>, title: &'static str) -> El {
    button(title, false)
        .key(key.into())
        .role("button")
        .label(title)
        .focusable(true)
        .press_on_return()
}

fn server_row(m: &Model, index: usize, server: &McpServer) -> El {
    let on = server.state == McpServerState::Enabled;
    let mut line = strip(12.).key(format!("mcp-{index}")).py(12.).child(
        col()
            .grow(1.)
            .min_w(0.)
            .gap(2.)
            .child(label(server.name.as_str(), 14., if on { WHITE } else { MUTED }).truncate())
            .child(label(&server.summary(), 13., SUB).truncate()),
    );
    let control = switch(on, true)
        .key(format!("mcp-switch-{index}"))
        .role("switch")
        .checked(on)
        .label(server.name.as_str().to_owned());
    if !m.editable() {
        return line.child(control.aria_disabled(true));
    }
    let removed = server.name.clone();
    let toggled = server.clone();
    line = line.child(action(format!("mcp-remove-{index}"), "Remove").on_press(
        move |s: &mut State| {
            edit_settings(s, |m| {
                m.mutate(|settings| {
                    settings.mcp.remove_server(&removed);
                });
            });
        },
    ));
    line.child(
        control
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut State| {
                edit_settings(s, |m| {
                    m.mutate(|settings| toggle_server(settings, &toggled));
                });
            }),
    )
}

pub(super) fn view(m: &Model) -> El {
    let mut head = strip(8.).child(label("Servers", 15., WHITE).grow(1.));
    if m.mcp.form.is_none() && m.editable() {
        head = head.child(action("mcp-add", "Add server").on_press(
            |s: &mut State, tx: &mut Tx| {
                edit_settings(s, Model::open_server_form);
                tx.focus(form::NAME, false);
            },
        ));
    }
    let mut list = card();
    for (index, server) in m.settings.mcp.servers.iter().enumerate() {
        if index > 0 {
            list = list.child(divider());
        }
        list = list.child(server_row(m, index, server));
    }
    if m.settings.mcp.servers.is_empty() {
        list = list.child(label(EMPTY, 14., SUB).py(16.));
    }
    let mut page = col().gap(12.).child(head);
    if let Some(form) = &m.mcp.form {
        page = page.child(form.view(m.mcp.adding.is_some()));
    }
    page = page.child(list);
    if let Load::Failed(problem) = &m.mcp.forgetting {
        page = page.child(label(problem, 13., BAD).wrap());
    }
    page.child(label(SECRETS_NOTE, 13., MUTED).wrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::press;
    use krad_domain::{McpTransport, McpValue, McpVariable};
    use rune::TextEdit;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn server(name: &str, secret: &str) -> Result<McpServer, Box<dyn std::error::Error>> {
        Ok(McpServer {
            name: name.parse()?,
            transport: McpTransport::Stdio {
                command: "npx".into(),
                args: Vec::new(),
                env: vec![McpVariable {
                    name: secret.parse()?,
                    value: McpValue::Secret,
                }],
            },
            state: McpServerState::Enabled,
        })
    }

    #[test]
    fn only_secrets_no_server_uses_any_more_are_forgotten() -> TestResult {
        let both = McpSettings {
            servers: vec![server("files", "TOKEN")?, server("search", "KEY")?],
            ..McpSettings::default()
        };
        let one = McpSettings {
            servers: vec![server("files", "TOKEN")?],
            ..McpSettings::default()
        };
        let forgotten = orphans(&both, &one);
        assert_eq!(forgotten.len(), 1);
        assert_eq!(forgotten[0].to_string(), "search/KEY");
        assert_eq!(orphans(&one, &both), []);
        Ok(())
    }

    #[test]
    fn a_server_is_added_switched_and_removed_from_the_page() {
        let mut model = Model::sample(Settings::default());
        model.show(crate::shell::SettingsPage::McpServers { is_adding: false });
        let mut state = State::default();
        state.home.settings = Load::Ready(model);
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                s.home
                    .settings_ref()
                    .map_or_else(rune::el, crate::features::settings::view)
            },
            (1200., 1200.),
            rune::Env::new(true, 1.),
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        press(&mut rt, "mcp-add");
        press(&mut rt, "mcp-submit");
        assert!(rt.find("mcp-problem").is_some());
        rt.update(|s, _| {
            edit_settings(s, |m| {
                if let Some(form) = &mut m.mcp.form {
                    form.name = TextEdit::new("files");
                    form.command = TextEdit::new("npx -y server");
                }
            });
        });
        rt.frame(0.);
        press(&mut rt, "mcp-submit");
        let servers = |rt: &rune::Runtime<State>| {
            rt.state
                .home
                .settings_ref()
                .map_or_else(Vec::new, |m| m.settings.mcp.servers.clone())
        };
        assert_eq!(servers(&rt)[0].summary(), "npx -y server");
        press(&mut rt, "mcp-switch-0");
        assert_eq!(servers(&rt)[0].state, McpServerState::Disabled);
        press(&mut rt, "mcp-remove-0");
        assert_eq!(servers(&rt), []);
    }
}
