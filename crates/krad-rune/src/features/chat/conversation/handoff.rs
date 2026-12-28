use super::{col, label, row, El, Model, State, DIM, SOFT};
use crate::{ui::markdown::Arrival, ui::provider, ui::theme::wash, ui::tokens::button};

pub(super) fn divider(model: &Model, index: usize, quoted: &str, at_start: bool) -> El {
    let key = (index, usize::MAX);
    let seat = model.seat;
    let expanded = model.expanded_outputs.contains(&key);
    let title = if expanded {
        "Hide transferred context"
    } else {
        "Show transferred context"
    };
    let rule = || rune::el().grow(1.).h(1.).fill(wash().alpha(0.13));
    let mut line = button(title)
        .key(format!("history-{index}"))
        .gap(6.)
        .px(8.)
        .h(26.)
        .press_on_return()
        .on_press(move |s: &mut State| seat.chat_mut(s).toggle_output(key))
        .child(label("⇄  Context handoff", 12., SOFT).shrink().truncate());
    let names = quoted
        .lines()
        .next()
        .and_then(|s| s.strip_prefix("> Context handoff "))
        .and_then(|s| serde_json::from_str::<[String; 4]>(s).ok());
    if let Some([from, previous, to, current]) = names {
        let color = if to == "Claude Code" { 0xde_835f } else { SOFT };
        line = line
            .child(provider::mark(&from))
            .child(
                label(previous, 12., SOFT)
                    .max_w(130.)
                    .shrink()
                    .truncate_fade(),
            )
            .child(label("→", 13., DIM))
            .child(provider::mark(&to))
            .child(
                label(current, 12., color)
                    .max_w(130.)
                    .shrink()
                    .truncate_fade(),
            );
    }
    let mut block = col().w_full().gap(6.).child(
        row()
            .center_y()
            .gap(8.)
            .child(rule())
            .child(line)
            .child(rule()),
    );
    if at_start {
        let mut restored = col().w_full().gap(16.);
        for (i, (role, text)) in crate::features::chat::start::restored_turns(quoted)
            .into_iter()
            .enumerate()
        {
            let item = if role == krad_domain::Speaker::User {
                row().child(rune::spacer()).child(
                    super::prompt_body()
                        .child(super::prompt_text(&text).key(format!("restored-prompt-{i}"))),
                )
            } else {
                col()
                    .gap(10.)
                    .child(super::assistant_text(
                        model,
                        &text,
                        super::Place::main((index, i)),
                        Arrival::Settled,
                    ))
                    .child(super::copy_button(
                        model,
                        super::ReplyId::Restored(i),
                        move |tx| tx.copy(&text),
                    ))
            };
            restored = restored.child(item.key(format!("restored-turn-{i}")));
        }
        block = restored.child(block);
    }
    if expanded {
        block = block.child(
            label(quoted, 13., SOFT)
                .key("quoted-history")
                .wrap()
                .selectable(true),
        );
    }
    block
}
