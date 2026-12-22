use super::*;
use rune::KeyPlatform;

pub(super) fn linux(c: char) -> KeyEvent {
    KeyEvent {
        key: Key::Command(c),
        mods: Mods {
            ctrl: true,
            shift: true,
            ..Mods::NONE
        },
    }
}

fn paste(rt: &mut Window, platform: KeyPlatform) {
    rt.set_key_platform(platform);
    let mac = KeyEvent {
        key: Key::Command('v'),
        mods: Mods {
            cmd: true,
            ..Mods::NONE
        },
    };
    rt.key(if platform == KeyPlatform::Mac {
        mac
    } else {
        linux('v')
    });
    rt.frame(0.01);
    rt.frame(0.01);
}

#[test]
fn paste_respects_the_shell_mode_and_reviews_line_breaks_before_writing(
) -> Result<(), Box<dyn Error>> {
    let (client, target) = shell()?;
    let mut rt = Window::new(
        State::default(),
        |s, _| {
            super::super::scaled_view(
                &s.home.detail.terminal,
                Some(&std::sync::Arc::default()),
                1.,
            )
        },
        (440., 360.),
        Env::new(true, 1.),
    );
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut watch = attach(&client, &target, &mut rt)?;
    wait_for(&mut rt, &mut watch, &client, "ready")?;
    command(
        &mut rt,
        r"stty raw -echo; printf '\033[?2004hcapturing\n'; dd bs=1 count=15 2>/dev/null | od -An -tx1 | tr -d ' '; printf '\033[?2004l'; stty sane",
    );
    wait_for(&mut rt, &mut watch, &client, "capturing")?;
    board.set_text(&"cancel\n".repeat(10_000));
    paste(&mut rt, KeyPlatform::Mac);
    assert!(rt.find("terminal-paste-review").is_some());
    assert!(rt.find("terminal-preview-0").is_some());
    assert!(rt.find("terminal-preview-9999").is_none());
    press(&mut rt, "terminal-cancel-paste");
    assert!(rt.find("terminal-paste-review").is_none());
    board.set_text("a\r\nb");
    paste(&mut rt, KeyPlatform::Linux);
    assert_eq!(
        rt.state
            .home
            .detail
            .terminal
            .paste
            .as_deref()
            .ok_or("missing preview")?
            .join("\n"),
        "a\nb"
    );
    press(&mut rt, "terminal-accept-paste");
    wait_for(
        &mut rt,
        &mut watch,
        &client,
        "1b5b3230307e610a621b5b3230317e",
    )?;
    assert!(rt.state.home.detail.terminal.paste.is_none());
    Ok(())
}
