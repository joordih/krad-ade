use super::{col, el, ink, label, mono, row, spacer, El, DIM, FG, GREEN, PANEL, RAISED, RED, SOFT};

const MARK_HEIGHT: f32 = 16.;
const DIFF_FONT: f32 = 12.5;
const ADDED: u32 = 0x0000_1401;
const REMOVED: u32 = 0x0024_0200;
const KEYWORD: u32 = 0x00f7_99c6;
const TYPE: u32 = 0x009e_99f7;
const LINES: &[(u8, &[(&str, u32)])] = &[
    (
        1,
        &[
            ("use", KEYWORD),
            (" std::sync::", FG),
            ("Arc", TYPE),
            (";", FG),
        ],
    ),
    (
        2,
        &[
            ("use", KEYWORD),
            (" tokio::sync::", FG),
            ("mpsc", TYPE),
            (";", FG),
        ],
    ),
    (3, &[]),
    (
        4,
        &[
            ("const ", KEYWORD),
            ("CAPACITY", 0x00ff_c1a4),
            (": ", FG),
            ("usize", TYPE),
            (" = ", FG),
            ("256", 0x00a2_bcff),
            (";", FG),
        ],
    ),
    (5, &[]),
    (
        6,
        &[("pub struct ", KEYWORD), ("EventBus", TYPE), (" {", FG)],
    ),
    (
        7,
        &[
            ("    tx: mpsc::", FG),
            ("Sender", TYPE),
            ("<", FG),
            ("Event", TYPE),
            (">,", FG),
        ],
    ),
    (8, &[("}", FG)]),
    (
        21,
        &[
            ("    pub fn ", KEYWORD),
            ("publish", 0x00c3_d4fd),
            ("(&", FG),
            ("self", KEYWORD),
            (", e: ", FG),
            ("Event", TYPE),
            (") {", FG),
        ],
    ),
    (22, &[("        ", FG), ("self.tx.try_send(e).ok();", FG)]),
    (22, &[("        ", FG), ("self.tx.send(e).await?;", FG)]),
    (23, &[("    }", FG)]),
];

fn files() -> El {
    let mut list = col().w(199.).px(8.).py(4.).gap(2.).child(
        row()
            .h(28.)
            .px(6.)
            .center_y()
            .child(label("Git changes", 13., SOFT))
            .child(spacer())
            .child(mono("+68 ", 12., GREEN))
            .child(mono("−6", 12., RED)),
    );
    for (name, status) in [
        ("runtime/src", ""),
        ("bus.rs", "A"),
        ("session.rs", "M"),
        ("krad-ui/src", ""),
        ("sidebar.rs", "M"),
        ("list.rs", "M"),
    ] {
        let mut entry = row().h(28.).px(6.).center_y().radius(6.);
        if !status.is_empty() {
            entry = entry.child(el().w(14.));
        }
        let added = status == "A";
        if added {
            entry = entry.fill(ink(RAISED));
        }
        list = list.child(
            entry
                .child(label(name, 13., if added { FG } else { SOFT }))
                .child(spacer())
                .child(label(status, 12., if added { GREEN } else { 0x00fd_e280 })),
        );
    }
    list
}
fn diff() -> El {
    let mut code = col().grow(1.).child(
        row()
            .h(36.)
            .px(14.)
            .gap(8.)
            .center_y()
            .child(label("A", 13., GREEN))
            .child(label("bus.rs", 13., FG))
            .child(label("runtime/src/", 13., DIM))
            .child(spacer())
            .child(mono("+64", 12., GREEN)),
    );
    for (index, &(n, pieces)) in LINES.iter().enumerate() {
        if n == 21 {
            code = code
                .child(el().h(4.))
                .child(
                    row()
                        .h(28.)
                        .center_y()
                        .fill(ink(0x001a_1a1a))
                        .child(el().w(44.))
                        .child(label("12 unmodified lines", 13., DIM)),
                )
                .child(el().h(4.));
        }
        let (bg, number, edge) = match index {
            1..=7 | 10 => (ADDED, GREEN, 0x0049_c970),
            9 => (REMOVED, RED, RED),
            _ => (PANEL, DIM, PANEL),
        };
        let mut line = row()
            .h(22.)
            .center_y()
            .fill(ink(bg))
            .child(el().size(2., 22.).fill(ink(edge)))
            .child(
                row()
                    .w(56.)
                    .child(spacer())
                    .child(mono(n.to_string(), DIFF_FONT, number))
                    .child(el().w(14.)),
            );
        for &(word, c) in pieces {
            let mut token = mono(word.trim_start_matches("    "), DIFF_FONT, c);
            if n == 22 && !word.trim().is_empty() {
                token = token
                    .font(rune::TextStyle::new(DIFF_FONT, 400.).mono().lh(MARK_HEIGHT))
                    .fill(ink(if bg == ADDED {
                        0x0001_2902
                    } else {
                        0x0043_0501
                    }));
            }
            line = line.child(token);
        }
        code = code.child(line);
    }
    row()
        .grow(1.)
        .child(files())
        .child(el().w(1.).fill(crate::ui::theme::wash().alpha(0.08)))
        .child(code)
}

fn terminal() -> El {
    const CYAN: u32 = 0x0065_d9eb;
    let prompt = || {
        row()
            .child(mono("~/krad-ade ", 13., CYAN))
            .child(mono("git:(", 13., DIM))
            .child(mono("runtime-split", 13., CYAN))
            .child(mono(") ", 13., DIM))
            .child(mono(">", 13., GREEN))
    };
    col()
        .px(16.)
        .pt(9.)
        .gap(2.)
        .child(prompt().child(mono(" cargo test -p krad-runtime -- bus::", 13., FG)))
        .child(row().child(mono("Compiling ", 13., GREEN)).child(mono(
            "krad-runtime v0.6.0",
            13.,
            FG,
        )))
        .child(row().child(mono("Finished ", 13., GREEN)).child(mono(
            "`test` profile in 3.12s",
            13.,
            FG,
        )))
        .child(mono("running 6 tests", 13., FG))
        .child(
            row()
                .child(mono("test result: ok. ", 13., GREEN))
                .child(mono("6 passed; 0 failed", 13., FG)),
        )
        .child(prompt().mt(12.))
}

pub(super) fn panel(active: bool) -> El {
    let bar = tabs(active, Some(4), TAB_WIDTH, |s, is_terminal| {
        s.session.terminal = is_terminal;
    });
    col()
        .w(600.)
        .radius(10.)
        .fill(ink(PANEL))
        .child(bar)
        .child(if active { terminal() } else { diff() })
}

use crate::ui::side_tabs::{tabs, TAB_WIDTH};
