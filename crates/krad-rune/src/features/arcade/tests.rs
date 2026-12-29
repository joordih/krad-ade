use super::board::{Heading, Play};
use super::cabinet::Game;
use super::*;
use crate::runtime::profile::{Environment, Group, Profile};
use crate::test_support::press;
use crate::State;
use krad_domain::ArcadeGame;
use rune::{Env, Mods, Runtime};

const WINDOW: (f32, f32) = (900., 400.);
const PAST: Duration = Duration::from_millis(48);
const TICK: Duration = Duration::from_millis(16);
const DEMO_TICKS: usize = 600;

fn arcade_view(s: &State, _: &mut rune::Cx<State>) -> rune::El {
    s.home.arcade.banner(WINDOW.0, WINDOW.1)
}

fn runtime() -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        arcade_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn event(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::default(),
    }
}

fn space() -> KeyEvent {
    event(Key::Text(KEY_SPACE.into()))
}

fn showing(rt: &mut Runtime<State>, game: Game) {
    while rt.state.home.arcade.cabinet.game != game {
        rt.state.home.arcade.cabinet.next_game();
    }
    rt.frame(0.);
}

#[test]
fn keys_pass_through_while_the_arcade_does_not_have_focus() {
    let mut rt = runtime();
    rt.update(|s, tx| {
        assert!(!s.home.arcade.key(&space(), tx));
        assert!(!s.home.arcade.key(&event(Key::Left), tx));
        assert!(!s.home.arcade.key(&event(Key::Escape), tx));
    });
    rt.update(|_, tx| tx.focus(NEXT_GAME, false));
    rt.frame(0.);
    rt.update(|s, tx| assert!(!s.home.arcade.key(&event(Key::Up), tx)));
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
}

#[test]
fn clicking_the_matrix_takes_control_and_focuses_the_arcade() {
    let mut rt = runtime();
    press(&mut rt, FOCUS_KEY);
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Playing);
    rt.update(|s, tx| {
        assert_eq!(tx.focused(), Some(FOCUS_KEY));
        assert!(s.home.arcade.key(&event(Key::Up), tx));
        assert!(!s.home.arcade.key(&event(Key::Text("x".into())), tx));
    });
}

#[test]
fn shortcuts_with_modifiers_reach_the_app_even_while_playing() {
    let mut rt = runtime();
    press(&mut rt, FOCUS_KEY);
    let shortcut = KeyEvent {
        key: Key::Text(KEY_A.into()),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    };
    rt.update(|s, tx| assert!(!s.home.arcade.key(&shortcut, tx)));
}

#[test]
fn escape_leaves_the_run_and_gives_the_keys_back() {
    let mut rt = runtime();
    press(&mut rt, FOCUS_KEY);
    rt.update(|s, tx| assert!(s.home.arcade.key(&event(Key::Escape), tx)));
    rt.frame(0.);
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
    rt.update(|s, tx| assert!(!s.home.arcade.key(&space(), tx)));
}

#[test]
fn a_run_lost_in_byte_run_scores_and_keeps_its_best() {
    let mut rt = runtime();
    showing(&mut rt, Game::Classic(ArcadeGame::ByteRun));
    press(&mut rt, FOCUS_KEY);
    rt.update(|s, tx| {
        assert!(!s.home.arcade.tick(tx));
        let mut frames = 0;
        while s.home.arcade.cabinet.play() == Play::Playing {
            s.home.arcade.last_frame = Instant::now().checked_sub(PAST);
            frames += usize::from(s.home.arcade.tick(tx));
        }
        assert!(frames > 0);
        s.home.arcade.last_frame = Instant::now().checked_sub(PAST);
        assert!(!s.home.arcade.tick(tx), "a lost run asked for a frame");
    });
    let cabinet = &rt.state.home.arcade.cabinet;
    assert_eq!(cabinet.play(), Play::Crashed);
    assert!(cabinet.points() > 0);
    assert_eq!(cabinet.best(), cabinet.points());
}

#[test]
fn every_demo_asks_for_a_frame_only_when_its_picture_changes() {
    let mut rt = runtime();
    for game in Game::ALL {
        showing(&mut rt, game);
        rt.update(|s, tx| {
            let arcade = &mut s.home.arcade;
            arcade.last_frame = None;
            assert!(!arcade.tick(tx));
            let mut frames = 0;
            for _ in 0..DEMO_TICKS {
                let shown = arcade.cabinet.picture();
                arcade.last_frame = Instant::now().checked_sub(TICK);
                let asked = arcade.tick(tx);
                assert_eq!(asked, arcade.cabinet.picture() != shown);
                frames += usize::from(asked);
            }
            assert!(frames > 0, "{game:?} never moved");
            let scrolls = matches!(game, Game::Orbit | Game::Classic(ArcadeGame::ByteRun));
            assert!(
                scrolls || frames < DEMO_TICKS,
                "{game:?} redrew on every tick"
            );
        });
    }
}

#[test]
fn arrows_and_wasd_steer_alike_and_space_or_enter_act() {
    for (arrow, letter) in [
        (Key::Up, KEY_W),
        (Key::Down, KEY_S),
        (Key::Left, KEY_A),
        (Key::Right, KEY_D),
    ] {
        assert!(steer_of(&arrow).is_some());
        assert_eq!(steer_of(&arrow), steer_of(&Key::Text(letter.into())));
        assert_eq!(
            steer_of(&arrow),
            steer_of(&Key::Text(letter.to_uppercase()))
        );
    }
    assert_eq!(steer_of(&space().key), Some(Steer::Action));
    assert_eq!(steer_of(&Key::Enter), Some(Steer::Action));
    assert_eq!(steer_of(&Key::Tab), None);
}

#[test]
fn releasing_an_arrow_stops_the_line_break_paddle() {
    let mut rt = runtime();
    showing(&mut rt, Game::Classic(ArcadeGame::LineBreak));
    press(&mut rt, FOCUS_KEY);
    rt.update(|s, tx| assert!(s.home.arcade.key(&event(Key::Right), tx)));
    assert!(rt.state.home.arcade.release(&event(Key::Right)));
    assert!(rt.state.home.arcade.release(&space()));
    assert!(!rt.state.home.arcade.release(&event(Key::Tab)));
    assert_eq!(steer_of(&Key::Right), Some(Steer::Turn(Heading::Right)));
}

#[test]
fn next_game_cycles_through_every_krad_game_in_the_demo() {
    let mut rt = runtime();
    let first = rt.state.home.arcade.cabinet.game;
    for game in Game::ALL
        .iter()
        .cycle()
        .skip_while(|game| **game != first)
        .skip(1)
        .take(Game::ALL.len())
    {
        press(&mut rt, NEXT_GAME);
        assert_eq!(rt.state.home.arcade.cabinet.game, *game);
        assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
    }
}

fn home() -> Runtime<State> {
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment {
            groups: vec![Group {
                name: "Krad".into(),
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.navigate(crate::Page::NewChat);
    let mut rt = Runtime::new(
        state,
        crate::view,
        crate::WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn app_key(rt: &mut Runtime<State>, key: Key) {
    rt.update(|s, tx| {
        crate::on_key(s, &event(key), tx);
    });
    rt.frame(0.);
}

#[test]
fn on_home_the_arcade_plays_from_the_keyboard_once_clicked() {
    let mut rt = home();
    press(&mut rt, FOCUS_KEY);
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Playing);
    app_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
    app_key(&mut rt, Key::Text(KEY_SPACE.into()));
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
}

#[test]
fn typing_in_the_composer_never_steers_the_arcade() {
    let mut rt = home();
    assert!(rt.find(FOCUS_KEY).is_some());
    press(&mut rt, "new-chat-draft");
    for key in [
        Key::Text(KEY_SPACE.into()),
        Key::Text(KEY_W.into()),
        Key::Left,
        Key::Up,
        Key::Enter,
    ] {
        app_key(&mut rt, key);
    }
    assert_eq!(rt.state.home.arcade.cabinet.play(), Play::Demo);
}

#[test]
fn closing_the_palette_restores_the_composer_focus_and_draft() {
    let mut rt = home();
    press(&mut rt, "new-chat-draft");
    rt.key(event(Key::Text("unsent".into())));
    rt.frame(0.);
    for keyboard in [true, false] {
        rt.update(crate::shell::commands::open_palette);
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        assert!(rt.state.palette.open);
        if keyboard {
            rt.key(event(Key::Escape));
        } else {
            rt.pointer_down(20., 20.);
            rt.pointer_up(20., 20.);
        }
        rt.frame(0.);
        assert!(!rt.state.palette.open);
        rt.update(|_, tx| assert_eq!(tx.focused(), Some("new-chat-draft")));
        assert_eq!(rt.state.home.start_chat.draft.text, "unsent");
    }
}
