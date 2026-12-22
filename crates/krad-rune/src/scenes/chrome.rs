use crate::{
    ui::{
        button, dot, finish_bar, label, title_row, BACKDROP, BELL, CONTROL, DIM, GRID, GUTTER, INK,
        MENU, MUTED, ONLINE, RADIUS, SEARCH, SECONDARY, SELECTED, WAITING,
    },
    Page, State,
};
use rune::{col, el, row, El};
const TAB_PADDING: f32 = 12.;
pub(crate) fn tabs(page: Page) -> El {
    if page == Page::Editor {
        return row()
            .items_center()
            .gap(4.)
            .child(
                row()
                    .px(2.)
                    .py(2.)
                    .radius(7.)
                    .fill(crate::ui::theme::color(0x12_1212))
                    .child(
                        el().h(28.)
                            .px(TAB_PADDING)
                            .center()
                            .child(label("ADE", SECONDARY))
                            .on_press(|s: &mut State| s.open(Page::Session)),
                    )
                    .child(
                        el().h(28.)
                            .px(TAB_PADDING)
                            .center()
                            .radius(5.)
                            .fill(crate::ui::theme::color(0x2e_2e2e))
                            .child(label("Editor", INK)),
                    ),
            )
            .child(el().w(4.))
            .child(label("krad-ade", MUTED))
            .child(crate::ui::tokens::label("/", 14., DIM).px(4.))
            .child(label("Split runtime from UI", INK));
    }
    let mut strip = row().gap(2.);
    for (name, target) in [
        ("Sessions", Page::Session),
        ("Notes", Page::Notes),
        ("Review", Page::Review),
        ("Kraddies", Page::Kraddie),
        ("Automations", Page::Automations),
    ] {
        let active = target == page
            || (target == Page::Session
                && matches!(page, Page::Attention | Page::Variants | Page::Settings));
        let tab = el()
            .role("button")
            .key(name)
            .label(name)
            .focusable(true)
            .px(TAB_PADDING)
            .h(CONTROL)
            .center()
            .radius(RADIUS)
            .child(label(name, if active { INK } else { SECONDARY }))
            .on_press(move |s: &mut State| s.navigate(target));
        strip = strip.child(if active {
            tab.current(rune::Current::Page)
                .fill(crate::ui::theme::color(SELECTED))
        } else {
            tab.hover_fill(crate::ui::theme::overlay(0xffff_ff0f))
        });
    }
    strip
}
pub(crate) fn shell(chrome: rune::ChromeInsets, page: Page, body: El) -> El {
    let bar = title_row(chrome)
        .child(button("Toggle sidebar", &MENU).on_press(|s: &mut State| {
            s.session.sidebar = !s.session.sidebar;
            s.open(Page::Session);
        }))
        .child(button("All sessions", &GRID).on_press(|s: &mut State| {
            s.session.sidebar = true;
            s.open(Page::Session);
        }))
        .child(
            button("Search", &SEARCH)
                .on_press(crate::scenes::new_chat::open)
                .mr(4.),
        )
        .child(tabs(page).key("view-tabs"))
        .child(el().key("title-space").grow(1.));
    let bar = window_end(bar, chrome);
    col()
        .w_full()
        .h_full()
        .fill(crate::ui::theme::color(BACKDROP))
        .child(bar)
        .child(row().grow(1.).px(GUTTER).pb(GUTTER).child(body))
}
pub(crate) fn window_end(bar: El, chrome: rune::ChromeInsets) -> El {
    let bar = bar
        .child(
            row()
                .key("workspace-status")
                .items_center()
                .h(28.)
                .px(10.)
                .gap(GUTTER)
                .child(dot(ONLINE))
                .child(label("krad-ade", SECONDARY))
                .child(label("·", DIM))
                .child(label("this Mac", MUTED)),
        )
        .child(
            button("Attention", &BELL)
                .on_press(|s: &mut State| {
                    if s.page == Page::Attention {
                        s.attention.closed = !s.attention.closed;
                    } else {
                        s.open(Page::Attention);
                    }
                })
                .child(dot(WAITING).absolute(19., 7.)),
        );
    finish_bar(bar, chrome, 4.)
}
