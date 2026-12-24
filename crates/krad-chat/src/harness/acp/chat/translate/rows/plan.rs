use agent_client_protocol_schema::v1::{
    PlanEntry, PlanEntryStatus, PlanId, PlanRemoved, PlanUpdate, PlanUpdateContent,
};
use krad_domain::{
    Checklist, ChecklistItem, ChecklistStatus, ToolCall, ToolKind as ShownKind, ToolOutput,
};

use super::Rows;
use crate::harness::acp::chat::output::shown_text_output;
use crate::harness::acp::paths::AgentPaths;
use crate::live::control::LiveEvent;

const PLAN_NAME: &str = "Plan";
const PLAN_REMOVED: &str = "Plan removed";

#[derive(Debug)]
pub(super) enum PlanState {
    Items(Vec<PlanEntry>),
    Markdown {
        content: String,
        path: Option<std::path::PathBuf>,
    },
}

#[derive(Debug)]
pub(super) struct PlanSlot {
    pub(super) id: PlanId,
    pub(super) state: PlanState,
}

const fn checklist_status(status: &PlanEntryStatus) -> ChecklistStatus {
    match status {
        PlanEntryStatus::InProgress => ChecklistStatus::InProgress,
        PlanEntryStatus::Completed => ChecklistStatus::Done,
        _ => ChecklistStatus::Pending,
    }
}

fn combined_checklist(plans: &[PlanSlot]) -> Checklist {
    let items = plans
        .iter()
        .flat_map(|slot| match &slot.state {
            PlanState::Items(entries) => entries
                .iter()
                .map(|entry| ChecklistItem {
                    text: entry.content.clone(),
                    status: checklist_status(&entry.status),
                })
                .collect::<Vec<_>>(),
            PlanState::Markdown { .. } => Vec::new(),
        })
        .collect();
    Checklist { items }
}

fn checklist_event(checklist: Checklist) -> LiveEvent {
    LiveEvent::Chat(krad_domain::ChatEvent::Checklist(checklist))
}

impl Rows {
    pub(in crate::harness::acp::chat) fn plan_update(
        &mut self,
        update: PlanUpdate,
        paths: &AgentPaths,
    ) -> Vec<LiveEvent> {
        match update.plan {
            PlanUpdateContent::Items(items) => {
                let plan_id = items.plan_id;
                let entries = items.entries;
                let mut events = Vec::new();
                if let Some(index) = self.plans.iter().position(|slot| slot.id == plan_id) {
                    if matches!(self.plans[index].state, PlanState::Markdown { .. }) {
                        events.extend(self.mark_removed(&plan_id, paths));
                    }
                    self.plans[index].state = PlanState::Items(entries);
                } else {
                    self.plans.push(PlanSlot {
                        id: plan_id,
                        state: PlanState::Items(entries),
                    });
                }
                events.push(checklist_event(combined_checklist(&self.plans)));
                events
            }
            PlanUpdateContent::Markdown(markdown) => {
                let plan_id = markdown.plan_id;
                let state = PlanState::Markdown {
                    content: markdown.content,
                    path: markdown.path,
                };
                let mut was_items = false;
                if let Some(slot) = self.plans.iter_mut().find(|slot| slot.id == plan_id) {
                    was_items = matches!(slot.state, PlanState::Items(_));
                    slot.state = state;
                } else {
                    self.plans.push(PlanSlot {
                        id: plan_id.clone(),
                        state,
                    });
                }
                let mut events = Vec::new();
                if was_items {
                    events.push(checklist_event(combined_checklist(&self.plans)));
                }
                events.extend(self.show_markdown(&plan_id, paths));
                events
            }
            _ => Vec::new(),
        }
    }

    pub(in crate::harness::acp::chat) fn plan_removed(
        &mut self,
        removed: &PlanRemoved,
        paths: &AgentPaths,
    ) -> Vec<LiveEvent> {
        let Some(index) = self
            .plans
            .iter()
            .position(|slot| slot.id == removed.plan_id)
        else {
            return Vec::new();
        };
        if matches!(self.plans[index].state, PlanState::Items(_)) {
            self.plans.remove(index);
            return vec![checklist_event(combined_checklist(&self.plans))];
        }
        let events = self.mark_removed(&removed.plan_id, paths);
        self.plans.remove(index);
        events
    }

    fn mark_removed(&mut self, id: &PlanId, paths: &AgentPaths) -> Vec<LiveEvent> {
        let Some(slot) = self.plans.iter().find(|slot| slot.id == *id) else {
            return Vec::new();
        };
        let PlanState::Markdown { path, .. } = &slot.state else {
            return Vec::new();
        };
        let summary = path.as_ref().map_or_default(|path| paths.shown(path));
        self.show_markdown_row(id, PLAN_REMOVED, &summary, String::new())
    }

    fn show_markdown(&mut self, id: &PlanId, paths: &AgentPaths) -> Vec<LiveEvent> {
        let Some(slot) = self.plans.iter().find(|slot| slot.id == *id) else {
            return Vec::new();
        };
        let PlanState::Markdown { content, path } = &slot.state else {
            return Vec::new();
        };
        let summary = path.as_ref().map_or_default(|path| paths.shown(path));
        let content = content.clone();
        self.show_markdown_row(id, PLAN_NAME, &summary, content)
    }

    fn show_markdown_row(
        &mut self,
        id: &PlanId,
        name: &str,
        summary: &str,
        content: String,
    ) -> Vec<LiveEvent> {
        let row = self.scoped_row_id("plan", id.0.as_ref());
        let call = ToolCall {
            id: Some(row.clone()),
            name: name.to_owned(),
            kind: ShownKind::Plan,
            summary: summary.to_owned(),
            edits: Vec::new(),
        };
        let output = if content.is_empty() {
            ToolOutput::default()
        } else {
            shown_text_output(content)
        };
        let mut events = self.ensure(row.clone(), call);
        events.extend(self.set_output(&row, output, true));
        events
    }
}
