use super::{Load, Model};
use krad_store::SidePanelChoice;
use rune::Tx;

#[derive(Default)]
pub(super) struct Memory {
    enabled: bool,
    saved: Load<SidePanelChoice>,
    kept: Option<SidePanelChoice>,
    write: Load<()>,
}

impl Memory {
    pub(super) fn problem(&self) -> Option<&str> {
        match &self.write {
            Load::Failed(message) => Some(message),
            _ => None,
        }
    }
}

impl Model {
    pub(crate) fn remember_side_panel(&mut self) {
        self.side_panel.enabled = true;
        self.side_panel
            .saved
            .start(|| Ok(krad_store::read_side_panel()));
    }

    pub(super) fn poll_side_panel(&mut self, tx: &mut Tx) -> bool {
        let memory = &mut self.side_panel;
        if !memory.enabled {
            return false;
        }
        let changed = memory.saved.poll(tx) | memory.write.poll(tx);
        if let Load::Ready(choice) = std::mem::take(&mut memory.saved) {
            memory.kept = Some(choice.clone());
            self.detail.restore_side_panel(choice);
            return true;
        }
        let now = self.detail.side_panel();
        if matches!(memory.write, Load::Pending(_))
            || memory.kept.as_ref().is_none_or(|kept| *kept == now)
        {
            return changed;
        }
        memory.kept = Some(now.clone());
        memory.write = Load::Idle;
        memory.write.start(move || {
            krad_store::write_side_panel(&now)
                .map_err(|error| format!("Could not save the side panel: {error}"))
        });
        changed
    }
}
