use super::{label, row, El, Model, State, LOADING_EARLIER};
use crate::{
    features::chat::{Messages, Seat, PAGE_SIZE},
    ui::tokens::{DIM, SOFT},
};
use krad_domain::ChatMessage;
use std::sync::Arc;

#[derive(Default)]
pub(crate) enum Page {
    #[default]
    Latest,
    Requested(usize),
    Loading(usize),
    Saved {
        start: usize,
        messages: Arc<[Arc<ChatMessage>]>,
    },
    Ready {
        start: usize,
        messages: Arc<[Arc<ChatMessage>]>,
    },
}

fn page_key(start: usize) -> String {
    format!("chat-page-{start}")
}

impl Model {
    pub(crate) fn history_key(&self) -> String {
        match &self.reading.page {
            Page::Saved { start, .. } | Page::Ready { start, .. } => page_key(*start),
            Page::Latest | Page::Requested(_) | Page::Loading(_) => {
                self.seat.key(super::HISTORY).into_owned()
            }
        }
    }

    pub(crate) fn show_saved(
        &mut self,
        index: usize,
        start: usize,
        messages: Arc<[Arc<ChatMessage>]>,
        tx: &mut rune::Tx,
    ) {
        if usize::MAX - index <= self.window() {
            self.show_message(index, start, usize::MAX, tx);
            return;
        }
        let key = super::rows::message_key(self.seat, index);
        if matches!(self.reading.page,Page::Saved{start:old,..} if old == start) {
            tx.scroll_key_to(key.clone(), 0.);
        }
        self.reading.position = Some((key, 0.));
        self.reading.page = Page::Saved { start, messages };
    }

    pub(crate) fn show_message(
        &mut self,
        index: usize,
        from: usize,
        total: usize,
        tx: &mut rune::Tx,
    ) {
        if index >= total {
            return;
        }
        let key = super::rows::message_key(self.seat, index);
        let mounted = matches!(self.reading.page, Page::Latest);
        self.reading.position = Some((key.clone(), 0.));
        if index >= from.max(total.saturating_sub(self.window())) {
            self.reading.page = Page::Latest;
            if mounted {
                tx.scroll_key_to(key, 0.);
            }
        } else {
            self.reading.page = Page::Requested(index.saturating_add(PAGE_SIZE).min(total));
        }
    }

    pub(crate) fn take_seek(&mut self) -> Option<usize> {
        let Page::Requested(end) = self.reading.page else {
            return None;
        };
        self.reading.page = Page::Loading(end);
        Some(end)
    }

    pub(crate) fn receive_page(
        &mut self,
        end: usize,
        result: Result<krad_protocol::ChatPage, String>,
    ) -> Result<(), String> {
        if !matches!(self.reading.page, Page::Loading(before) if before == end) {
            return Ok(());
        }
        let page = match result {
            Ok(page)
                if !page.messages.is_empty()
                    && page.from.checked_add(page.messages.len()) == Some(end) =>
            {
                page
            }
            other => {
                self.reading = super::super::Reading::default();
                return Err(other
                    .err()
                    .unwrap_or_else(|| "The conversation changed while reading history.".into()));
            }
        };
        self.reading.page = Page::Ready {
            start: page.from,
            messages: page.messages.into_iter().map(Arc::new).collect(),
        };
        Ok(())
    }
}

fn action(
    seat: Seat,
    key: &'static str,
    title: &'static str,
    press: impl Fn(&mut Model, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(title)
        .focusable(true)
        .center()
        .px(10.)
        .min_h(30.)
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(label(title, 13., SOFT))
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            let model = seat.chat_mut(s);
            model.selection = None;
            press(model, tx);
        })
}

pub(super) fn view(model: &Model, live: Option<(usize, usize)>) -> Option<El> {
    let (start, messages) = match &model.reading.page {
        Page::Saved { start, messages } if live.is_none() => (*start, messages),
        Page::Latest | Page::Saved { .. } => return None,
        _ if live.is_none() => return None,
        Page::Ready { start, messages } => (*start, messages),
        Page::Requested(_) | Page::Loading(_) => {
            return Some(
                rune::col()
                    .key("chat-restoring")
                    .grow(1.)
                    .center()
                    .child(label(LOADING_EARLIER, 13., DIM)),
            )
        }
    };
    let end = start + messages.len();
    let seat = model.seat;
    let mut bar = row().center().gap(4.);
    if let Some((from, total)) = live {
        if start > 0 {
            bar = bar.child(action(seat, "chat-prev-page", "Earlier", move |m, _| {
                m.reading = super::super::Reading::default();
                m.reading.page = Page::Requested(start);
            }));
        }
        bar = bar.child(label(format!("{}–{} / {total}", start + 1, end), 12., DIM));
        if end < total {
            bar = bar.child(action(seat, "chat-next-page", "Later", move |m, tx| {
                m.show_message(end, from, total, tx);
            }));
        }
    } else {
        bar = bar.child(label("Saved messages", 12., DIM));
    }
    bar = bar.child(action(seat, "chat-latest", "Latest", |m, _| {
        m.reading = super::super::Reading::default();
    }));
    let source = Messages::Saved(Arc::clone(messages), start);
    let list = rune::col()
        .w_full()
        .max_w(super::BODY_WIDTH + 2. * super::BODY_GUTTER)
        .px(super::BODY_GUTTER)
        .child(super::rows::list(seat, source, 0, true));
    Some(
        rune::col()
            .key("chat-paged")
            .grow(1.)
            .min_h(0.)
            .w_full()
            .items_center()
            .child(
                super::rows::viewport(model)
                    .key(page_key(start))
                    .grow(1.)
                    .min_h(0.)
                    .w_full()
                    .items_center()
                    .scroll(rune::ScrollSpec::stick_bottom())
                    .child(list),
            )
            .child(bar),
    )
}
