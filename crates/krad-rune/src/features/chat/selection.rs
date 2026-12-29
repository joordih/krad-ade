use super::Model;
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{button, icon, ink, label, DIM, FG, PANEL, RAISED},
    State,
};
use rune::{row, Cx, El, TextEdit, Tx};
use std::fmt::Write;

const QUOTE: Mark = Mark::new(Glyph::Quote, "M2 3h5v6l-3 4H2l2-5H2ZM9 3h5v6l-3 4H9l2-5H9Z");
const CHAT: Mark = Mark::new(Glyph::Chat, "M2 2h9v7H5l-3 2ZM13 6h1v8l-3-2H7v-1");

pub(crate) fn append_quote(draft: &mut TextEdit, text: &str) {
    let mut next = String::new();
    if !draft.text.is_empty() && !draft.text.ends_with('\n') {
        next.push('\n');
    }
    for line in text.trim().lines() {
        let _ = writeln!(next, "> {line}");
    }
    next.push('\n');
    super::pictures::append(draft, &next);
}

fn action(name: &'static str, path: Mark) -> El {
    button(name)
        .px(9.)
        .gap(6.)
        .child(icon(path, 15., DIM))
        .child(label(name, 14., FG))
}

pub(crate) fn selection_menu(m: &Model, cx: &Cx<State>, side: bool) -> Option<El> {
    let selection = m.selection.as_ref().filter(|_| !m.sending())?;
    let [left, top, width, height] = cx.layout(&m.history_key())?;
    let [x, y, _, h] = cx.selection_rects().into_iter().find(|[x, y, _, h]| {
        *x >= left && *x < left + width && *y + *h > top && *y < top + height
    })?;
    let menu_width = if side { 223. } else { 80. };
    let x = x.clamp(6., (cx.window_size().0 - menu_width - 6.).max(6.));
    let y = if y >= top + 42. { y - 42. } else { y + h + 5. };
    let quote = selection.clone();
    let seat = m.seat;
    let mut menu = row()
        .key("chat-selection-actions")
        .role("toolbar")
        .keeps_text_selection()
        .absolute(x, y)
        .h(38.)
        .padding(3.)
        .radius(9.)
        .fill(ink(PANEL))
        .border(1., ink(RAISED))
        .child(
            action("Cite", QUOTE).on_press(move |s: &mut State, tx: &mut Tx| {
                let chat = seat.chat_mut(s);
                if !chat.sending() {
                    append_quote(&mut chat.draft, &quote);
                    tx.clear_text_selection();
                    tx.focus(seat.key(super::composer::DRAFT), false);
                }
            }),
        );
    if side {
        let text = selection.clone();
        menu = menu.child(action("Ask in side chat", CHAT).on_press(
            move |s: &mut State, tx: &mut Tx| {
                tx.clear_text_selection();
                s.home.ask_in_side_chat(&text, tx);
            },
        ));
    }
    Some(menu)
}

#[cfg(test)]
mod tests {
    #[test]
    fn multiline_citation_preserves_draft() {
        let mut draft = rune::TextEdit::new("notes");
        super::append_quote(&mut draft, " α\nβ ");
        assert_eq!(draft.text, "notes\n> α\n> β\n\n");
    }
}

#[test]
fn dragging_and_clicking_cite_quotes_only_the_selection() -> Result<(), &'static str> {
    use krad_domain::{ChatMessage, Speaker};
    let mut rt = rune::Runtime::new(
        State::default(),
        |s: &State, cx: &mut Cx<State>| {
            let msg = ChatMessage::new(Speaker::User, "select some words here".to_owned());
            rune::col()
                .w_full()
                .h_full()
                .child(super::view(&s.home.chat, &[msg], false, None, &[]))
                .children(selection_menu(&s.home.chat, cx, true))
        },
        (800., 640.),
        rune::Env::new(true, 1.),
    );
    rt.frame(0.);
    let (x, y) = rt.find("current-question").ok_or("text")?;
    rt.pointer_down(x - 30., y);
    rt.pointer_move(x + 30., y);
    rt.frame(0.1);
    rt.pointer_up(x + 30., y);
    rt.frame(0.1);
    rt.settle_all();
    let selected = rt.state.home.chat.selection.clone().ok_or("selection")?;
    assert!(rt.find("Ask in side chat").is_some());
    let (x, y) = rt.find("Cite").ok_or("Cite")?;
    rt.pointer_down(x, y);
    rt.frame(0.06);
    rt.pointer_up(x, y);
    rt.frame(0.1);
    assert_eq!(
        rt.state.home.chat.draft_text(),
        format!("> {}\n\n", selected.trim())
    );
    Ok(())
}
