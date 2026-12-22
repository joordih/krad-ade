use super::*;
use rune::{Env, Runtime};

#[test]
fn cursor_matches_monospace_columns_even_with_proportional_editor_font() -> Result<(), &'static str>
{
    const PROMPT: &str = "minimal@Mac-iii WWW /project % ";
    for (scale, points) in [(1., 13u8), (2., 13), (1., 18), (2., 18)] {
        let mut state = State::default();
        let terminal = &mut state.home.detail.terminal;
        terminal.font.size = Some(krad_domain::FontSize::new(points));
        terminal.lines = vec![PROMPT.to_owned()].into();
        terminal.status = Status::Running;
        terminal.input = Some(std::sync::mpsc::channel().0);
        terminal.cursor = Some((0, PROMPT.len()));
        let mut rt = Runtime::new(
            state,
            |s, _| {
                let points = s
                    .home
                    .detail
                    .terminal
                    .font
                    .size
                    .map_or(13, krad_domain::FontSize::points);
                col()
                    .child(
                        row().child(
                            rune::text(PROMPT)
                                .font(terminal_font(
                                    f32::from(points) / TERM_FONT,
                                    family(&s.home.detail.terminal),
                                ))
                                .key("reference"),
                        ),
                    )
                    .child(scaled_view(
                        &s.home.detail.terminal,
                        Some(&Arc::default()),
                        1.,
                    ))
            },
            (640., 240.),
            Env::new(true, scale),
        );
        rt.add_static_font(include_bytes!(
            "../../../../assets/fonts/IBMPlexMono-Regular.ttf"
        ));
        rt.add_static_font(include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"));
        rt.set_font_families("Inter", "Inter");
        for _ in 0..4 {
            rt.frame(0.02);
        }
        let ([_, _, width, _], _) = rt.presented("reference").ok_or("no reference")?;
        let ([start, _, _, _], _) = rt.presented("terminal-line-0").ok_or("no prompt")?;
        let ([caret, _, _, _], _) = rt.presented("terminal-caret").ok_or("no cursor")?;
        assert!(
            (width - f32::from(points) * 0.6 * 31.).abs() < 1.,
            "width {width}"
        );
        assert!(
            (caret - start - width).abs() < 1.,
            "caret {caret}, start {start}, width {width}"
        );
    }
    Ok(())
}

#[test]
fn copying_depends_on_the_applied_mode_and_waits_for_release() -> Result<(), &'static str> {
    use krad_domain::CopyMode;
    use rune::{Key, KeyEvent, KeyPlatform, Mods};
    for slot in [super::super::Slot::Main, super::super::Slot::Split] {
        for mode in CopyMode::all() {
            let mut state = State::default();
            let terminal = slot.model(&mut state);
            terminal.slot = slot;
            terminal.lines = vec!["a short result".into()].into();
            let mut rt = Runtime::new(
                state,
                |s: &State, _| {
                    let terminal = if s.home.detail.terminal.lines.is_empty() {
                        &s.home.detail.split.terminal
                    } else {
                        &s.home.detail.terminal
                    };
                    scaled_view(terminal, Some(&Arc::default()), 1.)
                },
                (640., 240.),
                Env::new(true, 1.),
            );
            rt.add_static_font(include_bytes!(
                "../../../../assets/fonts/IBMPlexMono-Regular.ttf"
            ));
            let board = rune::clipboard::memory();
            rt.use_clipboard(&board);
            board.set_text("unchanged");
            rt.set_key_platform(KeyPlatform::Mac);
            rt.frame(0.);
            rt.update(|s, _| slot.model(s).copy_mode = mode);
            rt.frame(0.);
            let ([x, y, w, h], _) = rt.presented(&slot.line(0)).ok_or("missing output")?;
            rt.pointer_down(x + 1., y + h / 2.);
            rt.pointer_move(x + w - 1., y + h / 2.);
            rt.frame(0.);
            assert_eq!(
                board.text().as_deref().map(String::as_str),
                Some("unchanged")
            );
            rt.pointer_up(x + w - 1., y + h / 2.);
            rt.frame(0.);
            let expected = if mode.copies_on_select() {
                "a short result"
            } else {
                "unchanged"
            };
            assert_eq!(
                board.text().as_deref().map(String::as_str),
                Some(expected),
                "{mode:?}"
            );
            board.set_text("reset");
            let event = KeyEvent {
                key: Key::Command('c'),
                mods: Mods {
                    cmd: true,
                    ..Mods::NONE
                },
            };
            rt.update(|_, tx| assert!(clipboard::copy_output(mode, &event, tx)));
            rt.frame(0.);
            let expected = if mode.copies_on_shortcut() {
                "a short result"
            } else {
                "reset"
            };
            assert_eq!(
                board.text().as_deref().map(String::as_str),
                Some(expected),
                "{mode:?}"
            );
        }
    }
    Ok(())
}
