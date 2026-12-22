use crate::{
    scenes::session::{composer, sidebar, titlebar},
    ui::tokens::{button, ink, keys, label, mono, BG, DIM, FG, PANEL, RAISED, SOFT},
    Page, State,
};
use rune::{
    col, el, row, spacer, text_input, Color, Cx, El, Key, KeyEvent, TextEdit, TextStyle, Tx,
};

const GAMES: [(&str, u16); 4] = [
    ("byte run", 312),
    ("bug hunt", 48),
    ("line break", 1290),
    ("token trail", 87),
];
const STEP: f64 = 0.09;
const COMMANDS: [(&str, &str, &str, &str); 10] = [
    ("Sessions", "New chat", "in krad-ade", "⌘N"),
    ("Sessions", "New worktree session", "from main", "⌥⌘N"),
    ("Sessions", "Start a variant run", "2 to 4 agents", ""),
    ("Project tasks", "cargo test", "krad-runtime", ""),
    ("Project tasks", "just build-release", "justfile", ""),
    ("Project tasks", "cargo clippy --workspace", "Cargo", ""),
    (
        "Chats",
        "\"backpressure\"",
        "Split runtime from UI · today",
        "",
    ),
    ("Chats", "\"snapshot threshold\"", "Review !412 · 2h", ""),
    ("App", "Toggle work mode", "ADE / Editor", "⌘E"),
    ("App", "Open attention inbox", "5 waiting", "⇧⌘A"),
];

pub(crate) struct Model {
    game: usize,
    elapsed: f64,
    frame: i32,
    show_palette: bool,
    query: TextEdit,
    selected: usize,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            game: 3,
            elapsed: 0.,
            frame: 0,
            show_palette: false,
            query: TextEdit::new(""),
            selected: 0,
        }
    }
}

pub(crate) fn next_update(m: &Model) -> f64 {
    (STEP - m.elapsed).max(0.)
}

pub(crate) fn tick(s: &mut State, dt: f64) -> bool {
    let m = &mut s.new_chat;
    m.elapsed += dt;
    if m.elapsed < STEP {
        return false;
    }
    while m.elapsed >= STEP {
        m.elapsed -= STEP;
        m.frame += 1;
    }
    true
}

pub(crate) fn open(s: &mut State, tx: &mut Tx) {
    s.open(Page::NewChat);
    s.new_chat.show_palette = true;
    tx.focus("commands", false);
}
fn close(s: &mut State, tx: &mut Tx) {
    s.new_chat.show_palette = false;
    tx.focus("Command palette", false);
}
fn matches(m: &Model) -> impl Iterator<Item = usize> + '_ {
    let query = m.query.text.to_lowercase();
    COMMANDS
        .iter()
        .enumerate()
        .filter_map(move |(i, (_, cmd, sub, _))| {
            format!("{cmd} {sub}")
                .to_lowercase()
                .contains(&query)
                .then_some(i)
        })
}

pub(crate) fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Command('k') {
        open(s, tx);
        return true;
    }
    if !s.new_chat.show_palette {
        return false;
    }
    let count = matches(&s.new_chat).count();
    let selected = s.new_chat.selected;
    match event.key {
        Key::Escape => close(s, tx),
        Key::Enter if count > 0 => {
            let index = matches(&s.new_chat).nth(selected);
            if let Some(index) = index {
                select(s, tx, index);
            }
        }
        Key::Down if count > 0 => s.new_chat.selected = (selected + 1) % count,
        Key::Up if count > 0 => s.new_chat.selected = (selected + count - 1) % count,
        _ => return false,
    }
    true
}

fn select(s: &mut State, tx: &mut Tx, index: usize) {
    close(s, tx);
    let target = match index {
        2 => Page::Variants,
        6 => Page::Session,
        7 => Page::Review,
        8 => Page::Editor,
        9 => Page::Attention,
        _ => return,
    };
    s.open(target);
}

const PALETTE_WIDTH: f32 = 640.;
const PALETTE_INSET: f32 = 6.;
const COMMAND_HEIGHT: f32 = 36.;
const GROUP_HEIGHT: f32 = 28.;
const GROUP_PADDING: f32 = 4.;
const PLACEHOLDER: u32 = 0x75_7575;
const SELECTION: u32 = 0x2e_2e2e;

fn palette(m: &Model) -> El {
    let search = text_input(&m.query, TextStyle::new(15., 400.))
        .key("commands")
        .label("Search commands")
        .single_line()
        .px(2.)
        .grow(1.)
        .color(ink(FG))
        .placeholder(
            "Run a command, search chats or open a file",
            ink(PLACEHOLDER),
        )
        .on_edit(|s: &mut State| &mut s.new_chat.query)
        .on_input_change(|s: &mut State, _| s.new_chat.selected = 0)
        .on_input_key(on_key);
    let mut list = col().padding(PALETTE_INSET);
    let mut items = col();
    let mut top = PALETTE_INSET;
    let mut group = "";
    for (i, index) in matches(m).enumerate() {
        let (head, title, sub, shortcut) = COMMANDS[index];
        if group != head {
            items = items.child(
                row()
                    .h(GROUP_HEIGHT + GROUP_PADDING)
                    .pt(8.)
                    .px(10.)
                    .child(label(head, 12., DIM)),
            );
            group = head;
            top += GROUP_HEIGHT;
        }
        if i == m.selected {
            list = list.child(
                el().key("palette-selection")
                    .absolute(PALETTE_INSET, top)
                    .size(PALETTE_WIDTH - 2. * PALETTE_INSET, COMMAND_HEIGHT)
                    .radius(6.)
                    .fill(ink(SELECTION))
                    .frame_motion(crate::ui::motion::INSTANT),
            );
        }
        top += COMMAND_HEIGHT;
        let item = row()
            .key(title)
            .label(title)
            .role("button")
            .focusable(true)
            .center_y()
            .h(COMMAND_HEIGHT)
            .px(10.)
            .gap(8.)
            .child(label(title, 14., FG))
            .child(label(sub, 13., DIM))
            .child(spacer())
            .child(keys(shortcut, 12., DIM))
            .on_hover(move |s: &mut State| s.new_chat.selected = i)
            .on_press(move |s: &mut State, tx: &mut Tx| select(s, tx, index));
        items = items.child(item);
    }
    col()
        .absolute(392., 96.)
        .padding(1.)
        .box_shadow(rune::Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::srgba(0x0000_00b0),
            ..rune::Shadow::default()
        })
        .w(PALETTE_WIDTH + 2.)
        .fill(ink(0x001c_1c1c))
        .border(1., Color::WHITE.alpha(0.1))
        .radius(10.)
        .child(
            row()
                .h(48.)
                .px(14.)
                .gap(10.)
                .center_y()
                .child(rune::icon(&crate::ui::SEARCH, 16.).color(ink(DIM)))
                .child(search)
                .child(mono("esc", 12., DIM)),
        )
        .child(el().h(1.).fill(Color::srgba(0xffff_ff14)))
        .child(list.child(items))
}

const W: i32 = 56;
const H: i32 = 10;

pub(crate) fn lights(game: usize, t: i32) -> [[f32; 56]; 10] {
    let mut grid = [[0_f32; 56]; 10];
    let mut on = |x: i32, y: i32, v: f32| {
        if let Some(cell) = usize::try_from(y)
            .ok()
            .and_then(|i| grid.get_mut(i))
            .and_then(|line| line.get_mut(usize::try_from(x).ok()?))
        {
            *cell = cell.max(v);
        }
    };
    let wave = |center: f64, amp: f64, n: i32, period: f64| {
        let position = center + amp * (f64::from(n) / period).sin();
        (0..W)
            .find(|&cell| position < f64::from(cell) + 0.5)
            .unwrap_or(W - 1)
    };
    match game {
        0 => {
            let jump = wave(0., 3., t % 14, 14. / std::f64::consts::PI);
            for x in 0..W {
                on(x, 9, 0.25);
            }
            on(8, 8 - jump, 1.);
            on(8, 7 - jump, 1.);
            for offset in [0, 19, 37] {
                let x = W - 1 - (t + offset) % W;
                on(x, 8, 0.7);
                on(x, 7, 0.7);
            }
        }
        1 => {
            for i in 0..7 {
                let x = (i * 8 + 3) % W;
                let y = (t + i * 3) % (H + 4) - 2;
                on(x, y, 0.8);
                on(x + 1, y, 0.5);
            }
            let cursor = wave(28., 20., t, 12.);
            for x in cursor - 1..=cursor + 1 {
                on(x, 9, 1.);
            }
            on(cursor, 8, 1.);
        }
        2 => {
            for y in 0_i16..3 {
                let brightness = 0.35 + f32::from(y) * 0.1;
                let y = i32::from(y);
                for x in 0..W {
                    if (x + y) % 7 != 0 && (y != 2 || (x - t % W).abs() >= 3) {
                        on(x, y, brightness);
                    }
                }
            }
            on(
                (t % (2 * (W - 1)) - (W - 1)).abs(),
                3 + (t % 10 - 5).abs(),
                1.,
            );
            let paddle = wave(28., 18., t, 9.);
            for x in paddle - 3..=paddle + 3 {
                on(x, 9, 0.9);
            }
        }
        _ => {
            for offset in 0_i16..14 {
                let k = i32::from(offset);
                on(
                    (t - k).rem_euclid(W),
                    wave(4.5, 3.5, t - k, 6.),
                    1. - f32::from(offset) / 16.,
                );
            }
            for (x, y) in [(12, 2), (30, 7), (47, 3)] {
                if !(x..=x + 3).contains(&(t % W)) {
                    on(x, y, 0.55);
                }
            }
        }
    }
    grid
}
fn arcade(m: &Model) -> El {
    let mut board = col().gap(3.);
    for line in lights(m.game, m.frame) {
        let mut dots = row().gap(3.);
        for value in line {
            let color = if value == 0. {
                ink(0x0022_2222)
            } else {
                ink(FG).alpha(0.15 + 0.85 * value)
            };
            dots = dots.child(el().size(7., 7.).radius(2.).fill(color));
        }
        board = board.child(dots);
    }
    let (game, score) = GAMES[m.game];
    let best = format!("best {score}");
    let digits = rune::Span::new("best ".len(), best.len()).mono();
    col().gap(10.).items_center().child(board).child(
        row()
            .h(28.)
            .gap(12.)
            .center_y()
            .child(mono(game, 12.5, DIM))
            .child(label("·", 12.5, DIM))
            .child(
                rune::rich(best, vec![digits])
                    .offset(0., crate::ui::text_scale::code_offset(12.5))
                    .font(TextStyle::new(12.5, 400.).lh(20.))
                    .color(ink(DIM)),
            )
            .child(
                button("Next game")
                    .h(26.)
                    .px(8.)
                    .child(label("Next game", 12.5, SOFT))
                    .on_press(|s: &mut State| {
                        s.new_chat.game = (s.new_chat.game + 1) % GAMES.len();
                    }),
            ),
    )
}
fn composer_box(s: &State) -> El {
    let mut templates = row()
        .gap(6.)
        .center_y()
        .child(label("Templates", 13., DIM).mr(4.));
    for (title, page) in [
        ("Lead with workers", Page::Session),
        ("Variant run", Page::Variants),
        ("Review my diff", Page::Review),
        ("Chat with Bolt", Page::Kraddie),
    ] {
        templates = templates.child(
            row()
                .key(title)
                .focusable(true)
                .on_press(move |s: &mut State| s.open(page))
                .h(28.)
                .px(11.)
                .center_y()
                .radius(6.)
                .border(1., Color::WHITE.alpha(0.08))
                .child(label(title, 13., SOFT)),
        );
    }
    templates = templates.child(spacer()).child(
        button("Command palette")
            .h(28.)
            .px(10.)
            .gap(8.)
            .child(label("Command palette", 13., SOFT))
            .child(keys("⌘K", 12., DIM))
            .on_press(open),
    );
    let mut body = col()
        .gap(12.)
        .w(720.)
        .child(
            col()
                .h(114.)
                .padding(1.)
                .fill(ink(RAISED))
                .border(1., Color::WHITE.alpha(0.1))
                .radius(10.)
                .child(col().h(64.).padding(16.).child(label(
                    "Ask anything, / for commands, @ for context, $ for a Kraddie's memory...",
                    14.,
                    DIM,
                )))
                .child(composer::controls(&s.session, true, false)),
        )
        .child(templates);
    if let Some(h) = s.session.picker {
        body = body.child(composer::picker(h).absolute(150., -178.));
    }
    body
}

pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut body = row().px(8.).h(crate::ui::content_height(cx));
    if s.session.sidebar {
        body = body.child(sidebar(&s.session));
    }
    let mut panel = col()
        .grow(1.)
        .radius(10.)
        .fill(ink(PANEL))
        .items_center()
        .child(el().h(120.))
        .child(arcade(&s.new_chat))
        .child(el().h(40.))
        .child(composer_box(s));
    if s.new_chat.show_palette {
        panel = panel
            .child(
                el().absolute(0., 0.)
                    .w_full()
                    .h_full()
                    .fill(Color::srgba(0x0000_0080))
                    .radius(10.)
                    .key("Close palette")
                    .on_press(close),
            )
            .child(palette(&s.new_chat));
    }
    col()
        .w_full()
        .h_full()
        .fill(ink(BG))
        .child(titlebar(&s.session, true, cx.chrome_insets()))
        .child(body.child(panel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{press, scene};
    #[test]
    fn game_and_palette_have_independent_state() {
        let mut rt = scene(Page::NewChat);
        press(&mut rt, "Next game");
        assert_eq!(rt.state.new_chat.game, 0);
        press(&mut rt, "Command palette");
        assert!(rt.state.new_chat.show_palette);
        let highlight = rt.presented("palette-selection").map(|(bounds, _)| bounds);
        assert_eq!(highlight, Some([407., 224., 628., 36.]));
        rt.update(|s, _| s.new_chat.query = TextEdit::new("CLIPPY"));
        assert_eq!(matches(&rt.state.new_chat).collect::<Vec<_>>(), [5]);
        rt.frame(1. / 60.);
        press(&mut rt, "cargo clippy --workspace");
        assert!(!rt.state.new_chat.show_palette);
        assert_eq!(rt.state.new_chat.game, 0);
    }
}
