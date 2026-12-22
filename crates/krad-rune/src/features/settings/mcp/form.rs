use super::{action, Model};
use crate::{
    features::settings::{card, edit_settings, HOVER, INPUT_BORDER},
    ui::widgets::{c, font, label, strip, BAD, MUTED, SELECTED, SUB, WHITE},
    State,
};
use krad_domain::{
    McpSecret, McpServer, McpServerState, McpTransport, McpValue, McpVariable, McpVariableName,
};
use rune::{row, text_input, El, TextEdit, Tx};

pub(super) const NAME: &str = "mcp-name";
const FIELD_HEIGHT: f32 = 36.;
const LABEL_WIDTH: f32 = 110.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Transport {
    #[default]
    Command,
    Http,
}

impl Transport {
    const fn title(self) -> &'static str {
        match self {
            Self::Command => "Command",
            Self::Http => "HTTP",
        }
    }

    const fn secrets(self) -> &'static str {
        match self {
            Self::Command => "Variables",
            Self::Http => "Headers",
        }
    }
}

struct Secret {
    name: TextEdit,
    value: TextEdit,
}

#[derive(Default)]
pub(super) struct Form {
    transport: Transport,
    pub(super) name: TextEdit,
    pub(super) command: TextEdit,
    url: TextEdit,
    secrets: Vec<Secret>,
    pub(super) problem: Option<String>,
}

pub(super) struct Ready {
    pub(super) server: McpServer,
    pub(super) secrets: Vec<McpSecret>,
}

fn with_form(s: &mut State, edit: impl FnOnce(&mut Form)) {
    edit_settings(s, |m| {
        if let Some(form) = &mut m.mcp.form {
            edit(form);
        }
    });
}

fn form_mut(s: &mut State) -> Option<&mut Form> {
    s.home.settings_mut()?.mcp.form.as_mut()
}

impl Form {
    pub(super) fn ready(&self) -> Result<Ready, String> {
        let name = self
            .name
            .text
            .parse()
            .map_err(|error| format!("Name: {error}"))?;
        let mut variables: Vec<McpVariable> = Vec::new();
        let mut secrets = Vec::new();
        for secret in &self.secrets {
            let written = secret.name.text.trim();
            if written.is_empty() && secret.value.text.trim().is_empty() {
                continue;
            }
            let name: McpVariableName = written
                .parse()
                .map_err(|_| format!("{written:?} is not a valid name"))?;
            if variables.iter().any(|variable| variable.name == name) {
                return Err(format!("{name} is there twice"));
            }
            secrets.push(
                McpSecret::parse(&secret.value.text)
                    .ok_or_else(|| format!("Enter a value for {name}"))?,
            );
            variables.push(McpVariable {
                name,
                value: McpValue::Secret,
            });
        }
        let transport = match self.transport {
            Transport::Command => {
                let mut words = self.command.text.split_whitespace().map(str::to_owned);
                McpTransport::Stdio {
                    command: words
                        .next()
                        .ok_or("Enter the command that starts the server")?,
                    args: words.collect(),
                    env: variables,
                }
            }
            Transport::Http => McpTransport::Http {
                url: self
                    .url
                    .text
                    .parse()
                    .map_err(|error: krad_domain::HttpUrlError| error.to_string())?,
                headers: variables,
            },
        };
        Ok(Ready {
            server: McpServer {
                name,
                transport,
                state: McpServerState::Enabled,
            },
            secrets,
        })
    }

    fn kinds(&self) -> El {
        let mut kinds = row().gap(4.).role("radiogroup").label("Transport");
        for kind in [Transport::Command, Transport::Http] {
            let is_chosen = self.transport == kind;
            let item = strip(0.)
                .key(format!("mcp-kind-{}", kind.title()))
                .label(kind.title())
                .role("radio")
                .checked(is_chosen)
                .focusable(true)
                .press_on_return()
                .h(28.)
                .px(10.)
                .radius(6.)
                .child(label(
                    kind.title(),
                    13.,
                    if is_chosen { WHITE } else { SUB },
                ))
                .on_press(move |s: &mut State| with_form(s, |form| form.transport = kind));
            kinds = kinds.child(if is_chosen {
                item.fill(c(SELECTED))
            } else {
                item.hover_fill(crate::ui::theme::overlay(HOVER))
            });
        }
        kinds
    }

    fn target(&self) -> El {
        match self.transport {
            Transport::Command => line(
                "Command",
                field(
                    &self.command,
                    "mcp-command",
                    "Command",
                    "npx -y @scope/server",
                    |s| form_mut(s).map(|form| &mut form.command),
                ),
            ),
            Transport::Http => line(
                "Address",
                field(
                    &self.url,
                    "mcp-url",
                    "Address",
                    "https://example.com/mcp",
                    |s| form_mut(s).map(|form| &mut form.url),
                ),
            ),
        }
    }

    pub(super) fn view(&self, is_saving: bool) -> El {
        let mut body = card()
            .key("mcp-form")
            .py(16.)
            .gap(10.)
            .child(line("Transport", self.kinds()))
            .child(line(
                "Name",
                field(&self.name, NAME, "Name", "files", |s| {
                    form_mut(s).map(|form| &mut form.name)
                }),
            ))
            .child(self.target());
        let title = self.transport.secrets();
        for (index, secret) in self.secrets.iter().enumerate() {
            body = body.child(line(
                if index == 0 { title } else { "" },
                strip(8.)
                    .child(field(
                        &secret.name,
                        &format!("mcp-secret-name-{index}"),
                        "Secret name",
                        "NAME",
                        move |s| Some(&mut form_mut(s)?.secrets.get_mut(index)?.name),
                    ))
                    .child(field(
                        &secret.value,
                        &format!("mcp-secret-value-{index}"),
                        "Secret value",
                        "Value",
                        move |s| Some(&mut form_mut(s)?.secrets.get_mut(index)?.value),
                    )),
            ));
        }
        if let Some(problem) = &self.problem {
            body = body.child(label(problem, 13., BAD).key("mcp-problem").wrap());
        }
        let buttons = strip(8.)
            .child(
                action(
                    "mcp-secret-add",
                    match self.transport {
                        Transport::Command => "Add variable",
                        Transport::Http => "Add header",
                    },
                )
                .on_press(|s: &mut State| {
                    with_form(s, |form| {
                        form.secrets.push(Secret {
                            name: TextEdit::new(""),
                            value: TextEdit::new("").secure(),
                        });
                    });
                }),
            )
            .child(rune::spacer())
            .child(
                action("mcp-cancel", "Cancel")
                    .on_press(|s: &mut State| edit_settings(s, |m| m.mcp.close_form())),
            )
            .child(
                action("mcp-submit", if is_saving { "Saving…" } else { "Add" }).on_press(
                    |s: &mut State, tx: &mut Tx| {
                        edit_settings(s, Model::submit_server);
                        tx.focus(NAME, false);
                    },
                ),
            );
        body.child(buttons)
    }
}

fn line(title: &'static str, control: El) -> El {
    strip(12.)
        .child(label(title, 13., SUB).w(LABEL_WIDTH))
        .child(row().grow(1.).min_w(0.).child(control))
}

fn field(
    edit: &TextEdit,
    key: &str,
    title: &'static str,
    placeholder: &'static str,
    access: impl Fn(&mut State) -> Option<&mut TextEdit> + 'static,
) -> El {
    strip(0.)
        .h(FIELD_HEIGHT)
        .grow(1.)
        .min_w(0.)
        .px(10.)
        .radius(6.)
        .border(1., crate::ui::theme::overlay(INPUT_BORDER))
        .child(
            text_input(edit, font(13., 400.))
                .key(key.to_owned())
                .label(title)
                .single_line()
                .grow(1.)
                .color(c(WHITE))
                .placeholder(placeholder, c(MUTED))
                .on_edit_opt(access)
                .on_submit(|s: &mut State, _: &mut Tx| edit_settings(s, Model::submit_server)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(name: &str, value: &str) -> Secret {
        Secret {
            name: TextEdit::new(name),
            value: TextEdit::new(value).secure(),
        }
    }

    #[test]
    fn a_form_becomes_a_server_whose_secrets_are_set_aside() -> Result<(), String> {
        let form = Form {
            name: TextEdit::new(" files "),
            command: TextEdit::new("npx -y  @scope/server"),
            secrets: vec![secret("TOKEN", "t-1"), secret("", "")],
            ..Form::default()
        };
        let ready = form.ready()?;
        assert_eq!(ready.server.name.as_str(), "files");
        assert_eq!(ready.server.summary(), "npx -y @scope/server");
        assert_eq!(ready.server.secret_keys().len(), 1);
        assert_eq!(ready.secrets[0].expose(), "t-1");
        assert!(!format!("{:?}", ready.server).contains("t-1"));
        Ok(())
    }

    #[test]
    fn what_is_missing_or_unsafe_is_explained() {
        let mut form = Form {
            name: TextEdit::new("files"),
            ..Form::default()
        };
        let problem = |form: &Form| form.ready().err().unwrap_or_default();
        assert_eq!(problem(&form), "Enter the command that starts the server");
        form.transport = Transport::Http;
        form.url = TextEdit::new("http://10.0.0.3/mcp");
        assert!(problem(&form).starts_with("Use https://"));
        form.url = TextEdit::new("https://example.com/mcp");
        form.secrets = vec![secret("TOKEN", " ")];
        assert_eq!(problem(&form), "Enter a value for TOKEN");
        form.secrets = vec![secret("TOKEN", "a"), secret("TOKEN", "b")];
        assert_eq!(problem(&form), "TOKEN is there twice");
    }
}
