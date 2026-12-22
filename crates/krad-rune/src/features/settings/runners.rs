use super::{card, divider, edit_settings, mcp::action, Action, Model, INPUT_BORDER};
use crate::{
    ui::widgets::{c, dot, font, label, strip, switch, BAD, GOOD, MUTED, SUB, WHITE},
    State,
};
use krad_domain::{
    CloudRunner, CloudRunnerId, CloudSettings, Linger, OfflineWebhooks, RunnerCli, RunnerLogin,
    RunnerState,
};
use krad_protocol::{RunnerCommand, RunnerLogins, RunnerShown, RunnersSnapshot};
use rune::{col, spacer, text_input, El, TextEdit, Tx};

const NAME: &str = "runner-name";
const ADDRESS: &str = "runner-address";
const FIELD_HEIGHT: f32 = 36.;
const LABEL_WIDTH: f32 = 110.;
const EMPTY: &str = "No cloud runners yet.";
const HINT: &str = "Linux servers reached over SSH. Cloud sessions run there and keep going while this computer sleeps or Krad is closed.";
const NOTE: &str = "Krad copies its program to ~/.krad-ade on the server, installs a user service named krad-cloud-runner and pairs with it over SSH. Removing a runner removes that service and its pairing; the clones on the server stay.";
const LINGER: &str = "This server stops your services when you log out, so its sessions end with your last SSH login. Ask its administrator to run loginctl enable-linger for your user.";
const WEBHOOKS: &str = "Send webhooks while Krad is closed";
const SEPARATOR: &str = " · ";

#[derive(Default)]
struct Form {
    name: TextEdit,
    address: TextEdit,
    problem: Option<String>,
}

#[derive(Default)]
pub(crate) struct Runners {
    form: Option<Form>,
    known: RunnersSnapshot,
}

impl Runners {
    pub(super) fn close_form(&mut self) {
        self.form = None;
    }

    pub(super) fn load(&mut self, known: RunnersSnapshot) {
        self.known = known;
    }

    pub(super) fn state_changed(&mut self, shown: RunnerShown) {
        self.known.shown.retain(|kept| kept.runner != shown.runner);
        self.known.shown.push(shown);
    }

    pub(super) fn logins_changed(&mut self, logins: RunnerLogins) {
        self.known
            .logins
            .retain(|kept| kept.runner != logins.runner);
        self.known.logins.push(logins);
    }

    pub(super) fn forget(&mut self, runner: CloudRunnerId) {
        self.known.shown.retain(|kept| kept.runner != runner);
        self.known.logins.retain(|kept| kept.runner != runner);
    }

    fn state(&self, runner: CloudRunnerId) -> RunnerState {
        self.known
            .shown
            .iter()
            .find(|shown| shown.runner == runner)
            .map_or_else(Default::default, |shown| shown.state.clone())
    }
}

pub(super) fn saved_changes(before: &CloudSettings, after: &CloudSettings) -> Vec<RunnerCommand> {
    let added = after
        .runners
        .iter()
        .filter(|runner| before.find(runner.id).is_none())
        .map(|runner| RunnerCommand::Ensure { runner: runner.id });
    let removed = before
        .runners
        .iter()
        .filter(|runner| after.find(runner.id).is_none())
        .map(|runner| RunnerCommand::Remove { runner: runner.id });
    added.chain(removed).collect()
}

const fn cli_name(cli: RunnerCli) -> &'static str {
    match cli {
        RunnerCli::Claude => "Claude Code",
        RunnerCli::Codex => "Codex",
        RunnerCli::Opencode => "opencode",
        RunnerCli::Github => "GitHub CLI",
        RunnerCli::Gitlab => "GitLab CLI",
    }
}

fn state_label(state: &RunnerState) -> String {
    match state {
        RunnerState::NotConnected => "Not connected".into(),
        RunnerState::Connecting => "Connecting…".into(),
        RunnerState::SigningIn => "Signing in…".into(),
        RunnerState::Installing => "Installing the runner…".into(),
        RunnerState::Ready { .. } => "Ready".into(),
        RunnerState::UpdatePending { .. } => "Ready. The update starts once no session runs".into(),
        RunnerState::Failed { reason } => format!("Failed: {reason}"),
        RunnerState::Unknown => "In a state this version does not know".into(),
    }
}

const fn state_color(state: &RunnerState) -> u32 {
    match state {
        RunnerState::Ready { .. } | RunnerState::UpdatePending { .. } => GOOD,
        RunnerState::Failed { .. } => BAD,
        _ => MUTED,
    }
}

fn logins_label(logins: &RunnerLogins) -> Option<String> {
    let named = |title: &str, wanted: RunnerLogin| {
        let names: Vec<&str> = logins
            .logins
            .iter()
            .filter(|login| login.login == wanted)
            .map(|login| cli_name(login.cli))
            .collect();
        (!names.is_empty()).then(|| format!("{title}: {}", names.join(", ")))
    };
    let parts: Vec<String> = [
        named("Needs sign-in", RunnerLogin::SignedOut),
        named("Signed in", RunnerLogin::SignedIn),
        named("Checking", RunnerLogin::Checking),
        named("Not installed", RunnerLogin::Missing),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(SEPARATOR))
}

impl Model {
    pub(super) fn open_runner_form(&mut self) {
        if self.editable() {
            self.runners.form = Some(Form::default());
        }
    }

    fn submit_runner(&mut self) {
        if !self.editable() {
            return;
        }
        let Some(form) = &mut self.runners.form else {
            return;
        };
        let name = form.name.text.parse().map_err(|e| format!("Name: {e}"));
        let address = form
            .address
            .text
            .parse()
            .map_err(|e| format!("Address: {e}"));
        let (name, address) = match name.and_then(|name| Ok((name, address?))) {
            Ok(ready) => ready,
            Err(problem) => {
                form.problem = Some(problem);
                return;
            }
        };
        self.runners.form = None;
        self.mutate(|settings| {
            settings.cloud.add(name, address);
        });
    }

    fn command_runner(&mut self, command: RunnerCommand) {
        self.queue(Action::Runner(command));
    }
}

fn form_mut(s: &mut State) -> Option<&mut Form> {
    s.home.settings_mut()?.runners.form.as_mut()
}

fn field(
    title: &'static str,
    edit: &TextEdit,
    key: &'static str,
    placeholder: &'static str,
    access: impl Fn(&mut State) -> Option<&mut TextEdit> + 'static,
) -> El {
    strip(12.)
        .child(label(title, 13., SUB).w(LABEL_WIDTH))
        .child(
            strip(0.)
                .h(FIELD_HEIGHT)
                .grow(1.)
                .min_w(0.)
                .px(10.)
                .radius(6.)
                .border(1., crate::ui::theme::overlay(INPUT_BORDER))
                .child(
                    text_input(edit, font(13., 400.))
                        .key(key)
                        .label(title)
                        .single_line()
                        .grow(1.)
                        .color(c(WHITE))
                        .placeholder(placeholder, c(MUTED))
                        .on_edit_opt(access)
                        .on_submit(|s: &mut State, _: &mut Tx| {
                            edit_settings(s, Model::submit_runner);
                        }),
                ),
        )
}

fn form_view(form: &Form) -> El {
    let mut body = card()
        .key("runner-form")
        .py(16.)
        .gap(10.)
        .child(field("Name", &form.name, NAME, "Build box", |s| {
            form_mut(s).map(|form| &mut form.name)
        }))
        .child(field(
            "SSH address",
            &form.address,
            ADDRESS,
            "me@server or a name from ~/.ssh/config",
            |s| form_mut(s).map(|form| &mut form.address),
        ));
    if let Some(problem) = &form.problem {
        body = body.child(label(problem, 13., BAD).key("runner-problem").wrap());
    }
    body.child(
        strip(8.)
            .child(spacer())
            .child(
                action("runner-cancel", "Cancel")
                    .on_press(|s: &mut State| edit_settings(s, |m| m.runners.close_form())),
            )
            .child(
                action("runner-submit", "Add")
                    .on_press(|s: &mut State| edit_settings(s, Model::submit_runner)),
            ),
    )
}

fn webhooks_row(m: &Model, runner: &CloudRunner) -> El {
    let id = runner.id;
    let sends = runner.offline_webhooks == OfflineWebhooks::Send;
    let wanted = if sends {
        OfflineWebhooks::Off
    } else {
        OfflineWebhooks::Send
    };
    let control = switch(sends, true)
        .key(format!("runner-webhooks-{}", id.0))
        .role("switch")
        .checked(sends)
        .label(WEBHOOKS);
    let control = if m.editable() {
        control
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut State| {
                edit_settings(s, |m| {
                    m.mutate(|settings| {
                        settings.cloud.set_offline_webhooks(id, wanted);
                    });
                });
            })
    } else {
        control.aria_disabled(true)
    };
    strip(12.)
        .child(label(WEBHOOKS, 13., SUB).grow(1.).min_w(0.).wrap())
        .child(control)
}

fn runner_row(m: &Model, runner: &CloudRunner) -> El {
    let id = runner.id;
    let is_saved = m.saved.cloud.find(id).is_some();
    let state = m.runners.state(id);
    let mut head = strip(8.).child(dot(state_color(&state))).child(
        label(runner.name.as_str(), 14., WHITE)
            .truncate()
            .grow(1.)
            .min_w(0.),
    );
    if is_saved && m.live() {
        head = head.child(
            action(format!("runner-reconnect-{}", id.0), "Reconnect").on_press(
                move |s: &mut State| {
                    edit_settings(s, |m| {
                        m.command_runner(RunnerCommand::Reconnect { runner: id });
                    });
                },
            ),
        );
    }
    if m.editable() {
        head = head.child(
            action(format!("runner-remove-{}", id.0), "Remove").on_press(move |s: &mut State| {
                edit_settings(s, |m| {
                    m.mutate(|settings| {
                        settings.cloud.remove(id);
                    });
                });
            }),
        );
    }
    let status = if is_saved {
        state_label(&state)
    } else {
        "Connects once you apply the changes".into()
    };
    let mut body = col()
        .key(format!("runner-{}", id.0))
        .py(12.)
        .gap(6.)
        .child(head)
        .child(
            label(
                &format!("{}{SEPARATOR}{status}", runner.destination),
                13.,
                SUB,
            )
            .wrap(),
        );
    if state.linger() == Some(Linger::Unavailable) {
        body = body.child(label(LINGER, 13., MUTED).wrap());
    }
    let logins = m.runners.known.logins.iter().find(|l| l.runner == id);
    if let Some((logins, summary)) = logins.and_then(|l| Some((l, logins_label(l)?))) {
        let mut line = strip(8.).child(label(&summary, 13., SUB).grow(1.).min_w(0.).wrap());
        if m.live() {
            line = line.child(
                action(format!("runner-logins-{}", id.0), "Check again").on_press(
                    move |s: &mut State| {
                        edit_settings(s, |m| {
                            m.command_runner(RunnerCommand::CheckLogins { runner: id });
                        });
                    },
                ),
            );
        }
        body = body.child(line);
        if logins.logins.iter().any(|l| l.login.needs_sign_in()) {
            let how = format!(
                "Connect to {} from a terminal to sign in there.",
                runner.destination
            );
            body = body.child(label(&how, 13., MUTED).wrap());
        }
    }
    body.child(webhooks_row(m, runner))
}

pub(super) fn view(m: &Model) -> El {
    let mut head = strip(8.).child(label("Runners", 15., WHITE).grow(1.));
    if m.runners.form.is_none() && m.editable() {
        head = head.child(action("runner-add", "Add runner").on_press(
            |s: &mut State, tx: &mut Tx| {
                edit_settings(s, Model::open_runner_form);
                tx.focus(NAME, false);
            },
        ));
    }
    let mut page = col()
        .gap(12.)
        .child(head)
        .child(label(HINT, 13., SUB).wrap())
        .children(m.runners.form.as_ref().map(form_view));
    let mut list = card();
    for (index, runner) in m.settings.cloud.runners.iter().enumerate() {
        if index > 0 {
            list = list.child(divider());
        }
        list = list.child(runner_row(m, runner));
    }
    if m.settings.cloud.runners.is_empty() {
        list = list.child(label(EMPTY, 14., SUB).py(16.));
    }
    page = page.child(list);
    page.child(label(NOTE, 13., MUTED).wrap())
}

#[cfg(debug_assertions)]
impl Model {
    pub(crate) fn sample_runner(&mut self, runner: CloudRunnerId, logins: RunnerLogins) {
        self.show(crate::shell::SettingsPage::CloudRunners);
        let state = RunnerState::Ready {
            linger: Linger::Unavailable,
        };
        self.runners.state_changed(RunnerShown { runner, state });
        self.runners.logins_changed(logins);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::settings::adapter::Update, shell::SettingsPage, test_support::press, ui::Load,
        State,
    };
    use krad_domain::Settings;

    fn page() -> rune::Runtime<State> {
        let mut model = Model::sample(Settings::default());
        model.show(SettingsPage::CloudRunners);
        let mut state = State::default();
        state.home.settings = Load::Ready(model);
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                s.home
                    .settings_ref()
                    .map_or_else(rune::el, crate::features::settings::view)
            },
            (1200., 1400.),
            rune::Env::new(true, 1.),
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt
    }

    fn actions(rt: &mut rune::Runtime<State>) -> Vec<Action> {
        let mut taken = Vec::new();
        rt.update(|s, _| {
            edit_settings(s, |m| {
                taken = std::iter::from_fn(|| m.take_action()).collect();
            });
        });
        taken
    }

    fn save(rt: &mut rune::Runtime<State>) -> Vec<Action> {
        press(rt, "settings-apply");
        let asked = actions(rt);
        assert!(matches!(asked.as_slice(), [Action::Save(_)]));
        rt.update(|s, _| {
            edit_settings(s, |m| {
                for action in asked {
                    if let Action::Save(settings) = action {
                        m.apply(Update::Saved(settings));
                    }
                }
            });
        });
        rt.frame(0.);
        actions(rt)
    }

    #[test]
    fn a_runner_connects_once_it_is_saved_and_leaves_when_it_is_removed() {
        let mut rt = page();
        press(&mut rt, "runner-add");
        press(&mut rt, "runner-submit");
        assert!(rt.find("runner-problem").is_some());
        rt.update(|s, _| {
            if let Some(form) = form_mut(s) {
                form.name = TextEdit::new("Build box");
                form.address = TextEdit::new("me@build:2200");
            }
        });
        rt.frame(0.);
        press(&mut rt, "runner-submit");
        assert!(rt.find("runner-form").is_none());
        assert!(rt.find("runner-reconnect-1").is_none());
        assert_eq!(actions(&mut rt), []);
        let runner = CloudRunnerId(1);
        let ensure = Action::Runner(RunnerCommand::Ensure { runner });
        assert_eq!(save(&mut rt), [ensure]);
        press(&mut rt, "runner-reconnect-1");
        let reconnect = Action::Runner(RunnerCommand::Reconnect { runner });
        assert_eq!(actions(&mut rt), [reconnect]);
        press(&mut rt, "runner-remove-1");
        let remove = Action::Runner(RunnerCommand::Remove { runner });
        assert_eq!(save(&mut rt), [remove]);
    }

    #[test]
    fn what_needs_a_sign_in_comes_first() {
        let login = |cli, login| krad_protocol::CliLogin { cli, login };
        let logins = RunnerLogins {
            runner: CloudRunnerId(1),
            logins: vec![
                login(RunnerCli::Claude, RunnerLogin::SignedIn),
                login(RunnerCli::Codex, RunnerLogin::SignedOut),
                login(RunnerCli::Gitlab, RunnerLogin::Missing),
            ],
            claude_token: false,
        };
        assert_eq!(
            logins_label(&logins).as_deref(),
            Some("Needs sign-in: Codex · Signed in: Claude Code · Not installed: GitLab CLI")
        );
    }
}
