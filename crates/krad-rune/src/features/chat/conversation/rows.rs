use super::{answer, bubble, is_writing, label, El, Model, Speaker, State, Tx, ERROR};
use crate::ui::motion;
use crate::{
    features::chat::{editing::allows_edits, Messages, Seat, PAGE_SIZE},
    runtime::chat::feed::SharedChat,
};
use rune::col;

pub(in crate::features::chat) const ROWS: &str = "chat-rows";
const MESSAGE: &str = "chat-message-";
const ESTIMATE: f32 = 72.;
const GAP: f32 = 16.;

pub(super) fn message_key(seat: Seat, index: usize) -> String {
    format!("{}{index}", seat.key(MESSAGE))
}

pub(super) fn list(seat: Seat, source: Messages, first: usize, reduced: bool) -> El {
    let animate_tail = !reduced && matches!(&source, Messages::Live(_));
    let count = source.len() - first;
    let start = source.from() + first;
    let at_start = start == 0 && !matches!(&source, Messages::Live(chat) if chat.state.earlier);
    col()
        .key(seat.key(ROWS))
        .w_full()
        .gap(GAP)
        .growth(motion::ANSWERS)
        .virtual_rows_version((start, count, super::factor().to_bits()))
        .virtual_rows(
            count,
            ESTIMATE * super::factor(),
            move |_: &State, row| message_key(seat, start + row).into(),
            move |s: &State, row| {
                let message = source.at(first + row);
                let live = match &source {
                    Messages::Live(chat) => Some(chat),
                    Messages::Saved(..) => None,
                };
                let item = match message.speaker {
                    Speaker::User => {
                        let editable = seat == Seat::Main
                            && live.is_some_and(|chat| allows_edits(chat))
                            && s.home.can_edit_chat();
                        bubble(
                            seat.chat(s),
                            message,
                            start + row,
                            at_start && row == 0,
                            editable,
                        )
                    }
                    Speaker::Assistant => answer(
                        (seat.chat(s), s.home.bridge.subagents()),
                        &source,
                        first + row,
                        animate_tail && row + 1 == count,
                        seat == Seat::Main && live.is_some() && s.home.can_fork_chat(),
                    ),
                };
                let is_growing =
                    animate_tail && row + 1 == count && is_writing(seat.chat(s), message);
                let item = if let Some(error) = &message.error {
                    col()
                        .w_full()
                        .gap(GAP)
                        .child(item)
                        .child(label(error, 14., ERROR).wrap().selectable(true))
                } else {
                    item
                };
                motion::writing(item, is_growing, GAP / 2.)
            },
        )
}

pub(super) fn viewport(model: &Model) -> El {
    let position = model.reading.position.clone();
    let seat = model.seat;
    col()
        .selection_group(true)
        .on_selection_change(move |s: &mut State, change, tx| {
            if change.dragging() {
                tx.live_only();
                return;
            }
            seat.chat_mut(s).selection = change
                .selection()
                .filter(|v| !v.truncated() && !v.text().trim().is_empty())
                .map(|v| v.text().into());
        })
        .on_mount(move |s: &mut State, tx: &mut Tx| {
            seat.chat_mut(s).reading.restoring = false;
            tx.live_only();
            if let Some((key, y)) = &position {
                tx.scroll_key_to(key.clone(), *y);
            }
        })
        .on_scroll_offset_state(move |s: &mut State, pos, tx| {
            tx.live_only();
            if pos.max[1] - pos.offset[1] <= 1.
                && matches!(seat.chat_mut(s).reading.page, super::Page::Latest)
            {
                seat.chat_mut(s).reading.position = None;
            } else {
                tx.read_anchor(seat.key(ROWS), move |s: &mut State, anchor, tx| {
                    seat.chat_mut(s).reading.position = anchor;
                    tx.live_only();
                });
            }
        })
}

impl Model {
    fn reading_index(&self) -> Option<usize> {
        let (key, _) = self.reading.position.as_ref()?;
        key.strip_prefix(self.seat.key(MESSAGE).as_ref())?
            .parse()
            .ok()
    }

    pub(crate) fn preserve_page(&mut self, before: &SharedChat, after: &SharedChat) {
        let old = &before.tail;
        let new = &after.tail;
        if self.reading.restoring
            || !matches!(self.reading.page, super::Page::Latest)
            || old.chat != new.chat
            || new.len <= old.len
        {
            return;
        }
        let Some(index) = self.reading_index() else {
            return;
        };
        if index < old.from
            || index >= old.len
            || index >= new.from.max(new.len.saturating_sub(self.visible))
        {
            return;
        }
        let start = index.min(old.len.saturating_sub(PAGE_SIZE)).max(old.from);
        let end = old.len.min(start.saturating_add(PAGE_SIZE));
        let messages = (start..end)
            .map(|i| {
                i.checked_sub(new.from)
                    .and_then(|offset| new.messages.get(offset))
                    .or_else(|| old.messages.get(i - old.from))
                    .cloned()
            })
            .collect::<Option<_>>();
        if let Some(messages) = messages {
            self.reading.page = super::Page::Ready { start, messages };
        }
    }

    pub(crate) fn restore_window(&mut self, total: usize) -> Option<usize> {
        if !self.reading.restoring || !matches!(self.reading.page, super::Page::Latest) {
            return None;
        }
        let index = self.reading_index()?;
        let needed = total.checked_sub(index)?;
        if needed <= self.visible {
            return None;
        }
        if needed > 2 * PAGE_SIZE {
            self.reading.page = super::Page::Requested(index + PAGE_SIZE);
            return None;
        }
        self.visible = needed;
        Some(needed)
    }
}
