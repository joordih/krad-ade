use krad_domain::AcpAgentId;
use krad_protocol::AcpAuthListing;
use std::collections::{HashMap, VecDeque};

use super::{Action, Model};

#[derive(Default)]
pub(super) struct Accounts {
    pub(super) listed: HashMap<AcpAgentId, AcpAuthListing>,
    pub(super) confirming: Option<AcpAgentId>,
    waiting: VecDeque<AcpAgentId>,
    in_flight: Option<AcpAgentId>,
    open: bool,
}

impl Accounts {
    pub(super) fn close(&mut self) {
        self.open = false;
        self.waiting.clear();
    }

    pub(super) fn can_sign_out(&self, agent: AcpAgentId) -> bool {
        matches!(
            self.listed.get(&agent),
            Some(AcpAuthListing::Read {
                can_logout: true,
                ..
            })
        )
    }
}

impl Model {
    pub(super) fn request_acp_auth(&mut self) {
        if !self.accounts.open {
            self.accounts.open = true;
            self.accounts.listed.clear();
            self.accounts.waiting = self
                .settings
                .acp
                .all_agents()
                .into_iter()
                .map(|agent| agent.id)
                .collect();
        }
        self.next_acp_auth();
    }

    fn next_acp_auth(&mut self) {
        if !self.accounts.open || self.accounts.in_flight.is_some() {
            return;
        }
        let Some(agent) = self.accounts.waiting.pop_front() else {
            return;
        };
        if self.queue(Action::AcpAuthStatus { agent }) {
            self.accounts.in_flight = Some(agent);
        } else {
            self.accounts.waiting.push_front(agent);
        }
    }

    pub(super) fn acp_auth_answered(&mut self, agent: AcpAgentId, listing: Option<AcpAuthListing>) {
        if let Some(listing) = listing {
            self.accounts.listed.entry(agent).or_insert(listing);
        }
        if self.accounts.in_flight == Some(agent) {
            self.accounts.in_flight = None;
            self.next_acp_auth();
        }
    }

    pub(super) fn confirm_logout(&mut self, agent: AcpAgentId) {
        if self.queue(Action::AcpLogout { agent }) {
            self.accounts.confirming = None;
        }
    }
}
