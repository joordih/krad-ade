use crate::ui::tokens::keys;

use super::{
    chat, col, el, ink, label, mono, row, spacer, text_input, Action, Color, El, Entry,
    Environment, FileTarget, Handlers, KeyEvent, Model, Page, Results, ScrollSpec, State,
    TextStyle, Tx, BADGE_BG, BADGE_FG, DIM, FG, GROUP_HEIGHT, LIST, LIST_INSET, MAX_LIST_HEIGHT,
    MODAL_BG, MODAL_RADIUS, MODAL_TOP, MODAL_WIDTH, PLACEHOLDER, QUERY_KEY, ROW_HEIGHT,
    SEARCH_HEIGHT, SELECTION_BG, VISIBLE_ROWS,
};

fn badge(letter: &str) -> El {
    el().size(18., 18.)
        .radius(4.)
        .center()
        .fill(ink(BADGE_BG))
        .child(label(letter, 11., BADGE_FG).font(TextStyle::new(11., 600.)))
}

pub(super) fn open_file(s: &mut State, target: FileTarget) {
    s.palette.close();
    if !s
        .home
        .project_files()
        .is_some_and(|(project, _)| project == target.project)
    {
        return;
    }
    s.home.navigate(Page::Editor);
    let home = &mut s.home;
    home.editor
        .open_project_file(&target.project.root, target.relative, &home.drafts);
}

fn run(s: &mut State, action: &Action, handlers: Handlers, tx: &mut Tx) {
    match action {
        Action::Run(outcome) => (handlers.select)(s, *outcome, tx),
        Action::Message(key, index) => chat::show(s, key, *index, tx),
        Action::Note(hit) => super::notes::show(s, hit, tx),
        Action::Open(target) => open_file(s, target.clone()),
    }
}

fn entry_row(index: usize, entry: &Entry, handlers: Handlers) -> El {
    let action = entry.action.clone();
    let mut item = row()
        .key(format!("palette-item-{index}"))
        .label(entry.title.clone())
        .role("button")
        .focusable(true)
        .center_y()
        .h(ROW_HEIGHT)
        .px(10.)
        .gap(10.)
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .on_hover_change(move |s: &mut State, over, tx| {
            (handlers.hover)(s, index, over);
            tx.live_only();
        })
        .on_press(move |s: &mut State, tx: &mut Tx| run(s, &action, handlers, tx));
    if let Some(letter) = &entry.badge {
        item = item.child(badge(letter));
    }
    let mut title = label(entry.title.as_str(), 14., FG);
    if !entry.marks.is_empty() {
        title = title.spans(
            entry
                .marks
                .iter()
                .map(|mark| rune::Span::new(mark.start, mark.end).bold())
                .collect::<Vec<_>>(),
        );
    }
    item = item.child(title.min_w(0.).shrink().truncate_fade());
    if !entry.subtitle.is_empty() {
        item = item.child(
            label(entry.subtitle.as_str(), 13., DIM)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        );
    }
    item = item.child(spacer());
    if !entry.shortcut.is_empty() {
        item = item.child(keys(entry.shortcut, 12., DIM));
    }
    item
}

struct ListLayout {
    active: usize,
    modal_width: f32,
    max_height: f32,
    empty: &'static str,
}

fn entry_list(
    all_entries: &std::rc::Rc<Results>,
    env: Option<&Environment>,
    layout: &ListLayout,
    handlers: Handlers,
) -> El {
    let ListLayout {
        active,
        modal_width,
        max_height,
        empty,
    } = *layout;
    let mut list = col()
        .key(LIST)
        .padding(LIST_INSET)
        .max_h(max_height)
        .scroll(ScrollSpec::default());
    if all_entries.len() == 0 {
        let message = empty;
        return list.child(
            row()
                .key("palette-empty")
                .h(56.)
                .center()
                .child(label(message, 13., DIM)),
        );
    }
    let mut items = col().w_full();
    let groups = all_entries.groups();
    let mut top = LIST_INSET;
    for (pos, &(name, start)) in groups.iter().enumerate() {
        let end = groups
            .get(pos + 1)
            .map_or(all_entries.len(), |&(_, next)| next);
        items = items.child(
            row()
                .key(format!("palette-group-{name}"))
                .h(GROUP_HEIGHT)
                .pt(8.)
                .px(10.)
                .items_center()
                .child(label(name, 12., DIM)),
        );
        if active >= start {
            top += GROUP_HEIGHT;
        }
        if end - start > VISIBLE_ROWS {
            let source = std::rc::Rc::clone(all_entries);
            items = items.child(
                col()
                    .key(format!("palette-rows-{name}"))
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows_version((start, end))
                    .virtual_rows(
                        end - start,
                        ROW_HEIGHT,
                        move |_: &State, i| format!("palette-item-{}", start + i).into(),
                        move |s: &State, i| {
                            source
                                .entry(s.home.environment(), start + i)
                                .map_or_else(el, |entry| entry_row(start + i, &entry, handlers))
                        },
                    ),
            );
        } else {
            for i in start..end {
                if let Some(entry) = all_entries.entry(env, i) {
                    items = items.child(entry_row(i, &entry, handlers));
                }
            }
        }
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "Rune uses f32 coordinates for row positions"
    )]
    let offset = ROW_HEIGHT * active as f32;
    top += offset;
    list = list.child(
        el().key("palette-selection")
            .absolute(LIST_INSET, top)
            .size(modal_width - 2. * LIST_INSET, ROW_HEIGHT)
            .radius(6.)
            .fill(ink(SELECTION_BG))
            .frame_motion(crate::ui::motion::INSTANT),
    );
    list.child(items)
}

pub(crate) fn view(
    model: &Model,
    env: Option<&Environment>,
    width: f32,
    height: f32,
    handlers: Handlers,
) -> El {
    if !model.open {
        return el().key("palette-closed");
    }
    let all_entries = Results::new(model, env);
    let chat = model.chat.as_ref().filter(|chat| chat.all);

    let active = model.selected.min(all_entries.len().saturating_sub(1));
    let modal_width = MODAL_WIDTH.min((width - 32.).max(280.));
    let left = ((width - modal_width) * 0.5).max(0.);
    let top = MODAL_TOP.min((height * 0.2).max(24.));
    let max_list_height = (height - top - SEARCH_HEIGHT - 32.).clamp(120., MAX_LIST_HEIGHT);
    let search = text_input(&model.query, TextStyle::new(15., 400.))
        .key(QUERY_KEY)
        .label(if chat.is_some() {
            "Find in chat"
        } else {
            "Search commands"
        })
        .single_line()
        .px(2.)
        .grow(1.)
        .color(ink(FG))
        .placeholder(
            if chat.is_some() {
                "Find a message in this chat"
            } else {
                "Run a command, search chats or open a file"
            },
            ink(PLACEHOLDER),
        )
        .on_edit(handlers.edit)
        .on_input_change(move |s: &mut State, tx| {
            tx.scroll_to_instant(LIST, 0., 0.);
            s.palette.sync_files(&s.home);
            (handlers.change)(s);
        })
        .on_input_key(move |s: &mut State, event: &KeyEvent, tx: &mut Tx| {
            let took = (handlers.key)(s, event, tx);
            if let Some(target) = s.palette.take_opening() {
                open_file(s, target);
            }
            took
        });
    let search_bar = row()
        .h(SEARCH_HEIGHT)
        .px(14.)
        .gap(10.)
        .center_y()
        .child(
            rune::icon(crate::ui::glyphs::Glyph::Search.or(&crate::ui::SEARCH), 16.)
                .color(ink(DIM)),
        )
        .child(search)
        .child(mono("esc", 12., DIM));
    let dialog = col()
        .key("palette-modal")
        .absolute(left, top)
        .w(modal_width + 2.)
        .padding(1.)
        .hit()
        .fill(ink(MODAL_BG))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .radius(MODAL_RADIUS)
        .transition(rune::Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, rune::Curve::linear(0.))
        .box_shadow(rune::Shadow {
            y: 24.,
            blur: 72.,
            spread: -10.,
            color: Color::BLACK.alpha(0.7),
            ..rune::Shadow::default()
        })
        .child(search_bar)
        .child(el().h(1.).fill(crate::ui::theme::overlay(0xffff_ff14)))
        .child(entry_list(
            &all_entries,
            env,
            &ListLayout {
                active,
                modal_width,
                max_height: max_list_height,
                empty: model.empty_message(),
            },
            handlers,
        ));
    el().key("palette-overlay")
        .absolute(0., 0.)
        .size(width, height)
        .child(
            el().key("Close palette")
                .label("Close palette")
                .w_full()
                .h_full()
                .fill(crate::ui::theme::overlay(0x0000_0080))
                .on_press(move |s: &mut State, tx: &mut Tx| (handlers.close)(s, tx)),
        )
        .child(dialog)
}
