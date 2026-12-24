use super::{Bridge, Request, Update};
use crate::features::settings::{adapter, Action};
use crate::runtime::connect;
use krad_client::InProcess;
use krad_domain::ScaleStep;
use krad_protocol::{Command, SettingsCommand};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Settings {
    watch: Option<adapter::Watch>,
    integration: Option<Receiver<Option<adapter::Update>>>,
    auth: Option<adapter::AuthAsk>,
    connect: Option<connect::Host>,
}

impl Settings {
    pub(super) fn with_connect(connect: Option<connect::Host>) -> Self {
        Self {
            connect,
            ..Self::default()
        }
    }

    fn order_connect(&self, order: &connect::Order) -> Option<adapter::Update> {
        match &self.connect {
            Some(host) => host.order(order).err().map(adapter::Update::Connect),
            None => Some(adapter::Update::Connect(connect::Update::Status(
                connect::Status::default(),
            ))),
        }
    }

    pub(super) fn dispatch(&mut self, client: &InProcess, action: Action, emit: &impl Fn(Update)) {
        if let Some(update) = self.run(client, action) {
            emit(Update::Settings(update));
        }
    }

    pub(super) fn run(&mut self, client: &InProcess, action: Action) -> Option<adapter::Update> {
        match action {
            Action::Subscribe => {
                self.watch = Some(adapter::watch(client));
                self.auth = None;
                self.order_connect(&connect::Order::Report)
            }
            Action::AcpAuthStatus { spot, agent } => {
                match adapter::AuthAsk::send(client, spot.clone(), agent) {
                    Ok(ask) => {
                        self.auth = Some(ask);
                        None
                    }
                    Err(refused) => {
                        Some(adapter::Update::AcpAuthAnswered(spot, agent, Some(refused)))
                    }
                }
            }
            Action::IntegrationStatus | Action::InstallIntegration => {
                if self.integration.is_some() {
                    return Some(adapter::Update::Refused(
                        "Integration check already running".into(),
                    ));
                }
                let client = client.clone();
                let (send, receive) = channel();
                let job = std::thread::Builder::new()
                    .name("rune-integration".into())
                    .spawn(move || {
                        let _ = send.send(adapter::run(&client, action));
                    });
                match job {
                    Ok(_) => {
                        self.integration = Some(receive);
                        None
                    }
                    Err(error) => Some(adapter::Update::Refused(error.to_string())),
                }
            }
            Action::Connect(order) => self.order_connect(&order),
            _ => adapter::run(client, action),
        }
    }

    pub(super) fn poll(&mut self) -> Result<Vec<adapter::Update>, String> {
        let mut updates = match &mut self.watch {
            Some(watch) => watch.poll()?,
            None => Vec::new(),
        };
        if let Some(host) = &self.connect {
            updates.extend(host.updates().map(adapter::Update::Connect));
        }
        if let Some(answered) = self.auth.as_mut().and_then(adapter::AuthAsk::poll) {
            self.auth = None;
            updates.push(answered);
        }
        if let Some(input) = &self.integration {
            match input.try_recv() {
                Ok(update) => {
                    self.integration = None;
                    updates.extend(update);
                }
                Err(TryRecvError::Disconnected) => {
                    self.integration = None;
                    updates.push(adapter::Update::Refused(
                        "Integration worker stopped".into(),
                    ));
                }
                Err(TryRecvError::Empty) => (),
            }
        }
        Ok(updates)
    }
}

pub(super) fn appearance(client: &InProcess, command: SettingsCommand) -> Update {
    Update::AppearanceResult(adapter::send(client, Command::Settings(command)))
}

impl Bridge {
    pub(crate) fn toggle_appearance(&mut self, system_dark: bool) {
        self.change_appearance(SettingsCommand::ToggleAppearance { system_dark });
    }

    pub(crate) fn step_interface_scale(&mut self, step: ScaleStep) {
        self.change_appearance(SettingsCommand::StepInterfaceScale { step });
    }

    fn change_appearance(&mut self, command: SettingsCommand) {
        if self.connected() && !self.read_only() {
            if let Some(link) = &self.link {
                if link.send.send(Request::Appearance(command)).is_err() {
                    self.appearance_error = Some("Could not change appearance".into());
                }
            }
        }
    }
}
