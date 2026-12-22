use super::{Model, Slot, Status, INPUT_HEIGHT};
use crate::{
    ui::tokens::{button as control, ink, label, DIM, FG, RAISED},
    ui::Load,
    State,
};
use rune::{row, text_input, El, Key, KeyEvent, Mods, TextEdit, TextStyle, Tx};
use std::sync::{
    mpsc::{channel, Sender},
    Arc,
};

type Lines = Arc<[String]>;
pub(super) type Reply = Sender<Result<Lines, String>>;
pub(crate) const FIELD: &str = "terminal-query";
const FIND: &str = "Find in terminal";

pub(super) struct Search {
    slot: Slot,
    field: TextEdit,
    history: Load<Lines>,
    needle: String,
    matches: Load<Vec<usize>>,
    position: usize,
    origin: Option<String>,
    saved: Option<Lines>,
}

impl Model {
    pub(crate) fn find(&mut self, tx: &mut Tx) {
        self.paste = None;
        self.search.get_or_insert_with(|| Search {
            slot: self.slot,
            field: TextEdit::new(""),
            history: Load::Idle,
            needle: String::new(),
            matches: Load::Idle,
            position: 0,
            saved: None,
            origin: tx.focused().map(str::to_owned),
        });
        tx.focus(self.slot.field(), false);
    }

    fn finish_find(&mut self, tx: &mut Tx) {
        let Some(search) = self.search.take() else {
            return;
        };
        if let Some(key) = search
            .origin
            .filter(|key| key != FIND && key != crate::features::palette::QUERY_KEY)
        {
            tx.focus(key, false);
        } else if self.input.is_some() {
            tx.focus(self.slot.input(), false);
        }
        tx.scroll_to_bottom_instant(self.slot.output());
    }

    pub(crate) fn poll_search(&mut self, saved: &Lines, tx: &mut Tx) -> bool {
        let Some(search) = &mut self.search else {
            return false;
        };
        if search
            .saved
            .as_ref()
            .is_some_and(|prior| !Arc::ptr_eq(prior, saved))
        {
            self.search = None;
            return true;
        }
        if matches!(search.history, Load::Idle) && !search.field.text.is_empty() {
            search.history = if let Some(sender) = self
                .history_request
                .as_ref()
                .filter(|_| self.status == Status::Running)
            {
                let (reply, receiver) = channel();
                if sender.send(reply).is_err() {
                    Load::Failed("Terminal disconnected".into())
                } else {
                    Load::Pending(receiver)
                }
            } else if self.lines.is_empty() {
                search.saved = Some(Arc::clone(saved));
                Load::Ready(Arc::clone(saved))
            } else {
                Load::Ready(Arc::clone(&self.lines))
            };
        }
        search.poll(tx)
    }
}

impl Search {
    pub(super) fn snapshot(&self) -> Option<&Lines> {
        if let Load::Ready(lines) = &self.history {
            Some(lines)
        } else {
            None
        }
    }

    fn hits(&self) -> &[usize] {
        match &self.matches {
            Load::Ready(rows) if self.field.text == self.needle => rows,
            _ => &[],
        }
    }

    pub(super) fn selected(&self) -> Option<usize> {
        self.hits().get(self.position).copied()
    }

    fn reveal(&self, tx: &mut Tx) {
        if let Some(line) = self.selected() {
            tx.scroll_center_in_instant(self.slot.output(), self.slot.line(line));
        }
    }

    fn poll(&mut self, tx: &mut Tx) -> bool {
        let loaded = self.history.poll(tx);
        let done = self.matches.poll(tx);
        if matches!(self.matches, Load::Pending(_)) {
            return loaded;
        }
        if self.needle != self.field.text {
            let Some(lines) = self.snapshot().cloned() else {
                return loaded;
            };
            self.needle.clone_from(&self.field.text);
            self.matches = Load::Idle;
            self.position = 0;
            if !self.needle.is_empty() {
                let query = self.needle.to_lowercase();
                self.matches.start(move || {
                    Ok(lines
                        .iter()
                        .enumerate()
                        .rev()
                        .filter_map(|(i, line)| line.to_lowercase().contains(&query).then_some(i))
                        .collect())
                });
                tx.request_poll();
            }
            return true;
        }
        if done {
            self.reveal(tx);
        }
        loaded || done
    }

    fn advance(&mut self, newer: bool, tx: &mut Tx) {
        let len = self.hits().len();
        if len > 0 {
            self.position = if newer {
                (self.position + len - 1) % len
            } else {
                (self.position + 1) % len
            };
            self.reveal(tx);
        }
        tx.focus(self.slot.field(), false);
    }

    fn status(&self) -> String {
        if self.field.text.is_empty() {
            return String::new();
        }
        if matches!(self.history, Load::Failed(_)) || matches!(self.matches, Load::Failed(_)) {
            return "Unavailable".into();
        }
        if self.needle != self.field.text || !matches!(self.matches, Load::Ready(_)) {
            return "Searching…".into();
        }
        match self.hits().len() {
            0 => "No matches".into(),
            n => format!("{} / {n}", self.position + 1),
        }
    }
}

fn on_key(slot: Slot, s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let terminal = slot.model(s);
    if terminal
        .search
        .as_ref()
        .is_some_and(|search| super::clipboard::edit_shortcut(&search.field, event, tx))
    {
        return true;
    }
    match event.key {
        Key::Escape => terminal.finish_find(tx),
        Key::Enter
            if Mods {
                shift: false,
                ..event.mods
            } == Mods::NONE =>
        {
            if let Some(search) = &mut terminal.search {
                search.advance(event.mods.shift, tx);
            }
        }
        _ => return false,
    }
    true
}

fn step(slot: Slot, name: &'static str, arrow: &str, newer: bool) -> El {
    control(name)
        .size(24., 26.)
        .child(label(arrow, 15., FG))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            if let Some(search) = &mut slot.model(s).search {
                search.advance(newer, tx);
            }
        })
}

pub(super) fn bar(search: &Search) -> El {
    let slot = search.slot;
    let input = text_input(&search.field, TextStyle::new(13., 400.))
        .key(slot.field())
        .label(FIND)
        .single_line()
        .grow(1.)
        .min_w(0.)
        .px(8.)
        .h(26.)
        .center_y()
        .radius(5.)
        .fill(ink(RAISED))
        .on_edit_opt(move |s: &mut State| Some(&mut slot.model(s).search.as_mut()?.field))
        .on_input_key(move |s: &mut State, event, tx| on_key(slot, s, event, tx))
        .placeholder("Find in output", ink(DIM))
        .color(ink(FG));
    row()
        .key("terminal-find")
        .h(INPUT_HEIGHT)
        .px(8.)
        .gap(4.)
        .items_center()
        .child(input)
        .child(label(search.status(), 12., DIM))
        .child(step(slot, "Older match", "↑", false))
        .child(step(slot, "Newer match", "↓", true))
        .child(
            control("Close terminal search")
                .size(24., 26.)
                .child(crate::ui::tokens::close_icon(16., FG))
                .on_press(move |s: &mut State, tx: &mut Tx| slot.model(s).finish_find(tx)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn settle(model: &mut Model, saved: &Lines, tx: &mut Tx) -> Result<(), &'static str> {
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            model.poll_search(saved, tx);
            if model
                .search
                .as_ref()
                .is_some_and(|s| matches!(s.matches, Load::Ready(_)) && s.needle == s.field.text)
            {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err("Missing search results")
    }

    #[test]
    fn saved_search_keeps_only_the_latest_query_and_closes_with_the_pane(
    ) -> Result<(), &'static str> {
        let mut model = Model::default();
        let mut tx = Tx::default();
        let saved: Lines = ["café".into(), "water".into(), "CAFÉ".into()].into();
        model.find(&mut tx);
        assert!(!model.poll_search(&saved, &mut tx));
        model
            .search
            .as_mut()
            .ok_or("missing field")?
            .field
            .replace_text("water");
        model.poll_search(&saved, &mut tx);
        model
            .search
            .as_mut()
            .ok_or("missing field")?
            .field
            .replace_text("café");
        settle(&mut model, &saved, &mut tx)?;
        let search = model.search.as_mut().ok_or("missing hits")?;
        assert_eq!(search.hits(), [2, 0]);
        assert_eq!(search.status(), "1 / 2");
        search.advance(true, &mut tx);
        assert_eq!(search.selected(), Some(0));
        search.field.replace_text("missing");
        assert_eq!(search.selected(), None);
        settle(&mut model, &saved, &mut tx)?;
        assert_eq!(
            model.search.as_ref().ok_or("missing status")?.status(),
            "No matches"
        );
        assert!(model.poll_search(&Arc::default(), &mut tx));
        assert!(model.search.is_none());
        Ok(())
    }
}
