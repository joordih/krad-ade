use krad_protocol::Problem;
use krad_store::{Artifacts, ChatImages, Secrets};

use crate::app_events::EventsSetup;
use crate::bus::BusSetup;
use crate::clock::RuntimeClock;
use crate::cloud::runners::OwnRunner;
use crate::environments::EnvironmentsSetup;
use crate::hosts::HostTools;
use crate::kraddies::KraddiesSetup;
use crate::settings::SettingsSetup;

#[derive(Clone, Debug)]
pub struct RuntimeSetup {
    pub bus: Option<BusSetup>,
    pub events: Option<EventsSetup>,
    pub environments: EnvironmentsSetup,
    pub settings: SettingsSetup,
    pub kraddies: KraddiesSetup,
    pub secrets: Secrets,
    pub chat_images: Option<ChatImages>,
    pub artifacts: Option<Artifacts>,
    pub host_tools: HostTools,
    pub own_runner: Option<OwnRunner>,
    pub startup_problems: Vec<Problem>,
    pub clock: RuntimeClock,
    pub terminals_on_demand: bool,
    pub save_after_client_edits: bool,
}

impl Default for RuntimeSetup {
    fn default() -> Self {
        Self {
            bus: None,
            events: None,
            environments: EnvironmentsSetup::default(),
            settings: SettingsSetup::default(),
            kraddies: KraddiesSetup::default(),
            secrets: Secrets::in_memory(),
            chat_images: None,
            artifacts: None,
            host_tools: HostTools::default(),
            own_runner: None,
            startup_problems: Vec::new(),
            clock: RuntimeClock::default(),
            terminals_on_demand: false,
            save_after_client_edits: false,
        }
    }
}
