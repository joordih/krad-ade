use crate::{
    features::chat::{
        start::{home_view, Stage},
        view, view_with_meta, Meta, Seat,
    },
    test_support::press,
    ui::field::{MAX_TEXT_HEIGHT, VIEWPORT},
    State,
};
use krad_domain::{BetaSettings, HomeDesign};
use rune::{Cx, El, Env, Runtime, TextEdit};

const WINDOW: (f32, f32) = (800., 700.);
const FRAME: f64 = 1. / 60.;
const LONG_WORD: usize = 300;
const ENDLESS_WORD: usize = 5000;
const TOLERANCE: f32 = 0.5;

struct Surface {
    name: &'static str,
    view: fn(&State, &mut Cx<State>) -> El,
    draft: fn(&mut State) -> &mut TextEdit,
    input: &'static str,
    face: &'static str,
    send: &'static str,
}

fn home(s: &State, design: HomeDesign) -> El {
    home_view(
        &s.home.start_chat,
        "krad",
        (&[], None),
        false,
        None,
        &Stage {
            games: None,
            available: WINDOW.0,
            height: WINDOW.1,
            beta: BetaSettings {
                home: design,
                ..BetaSettings::default()
            },
        },
        true,
    )
}

const PANEL: f32 = 420.;

const SURFACES: [Surface; 4] = [
    Surface {
        name: "session",
        view: |s, _| view(&s.home.chat, &[], false, None, &[]),
        draft: |s| &mut s.home.chat.draft,
        input: "chat-draft",
        face: "chat-composer",
        send: "chat-send",
    },
    Surface {
        name: "subagent",
        view: |s, _| {
            let meta = Meta {
                panel_width: Some(PANEL),
                ..Meta::default()
            };
            view_with_meta(Seat::Subagent.chat(s), &[], false, None, &[], &meta).w(PANEL)
        },
        draft: |s| &mut Seat::Subagent.chat_mut(s).draft,
        input: "subagent-chat-draft",
        face: "subagent-chat-composer",
        send: "subagent-chat-send",
    },
    Surface {
        name: "classic home",
        view: |s, _| home(s, HomeDesign::Classic),
        draft: |s| &mut s.home.start_chat.draft,
        input: "new-chat-draft",
        face: "new-chat-composer",
        send: "Send",
    },
    Surface {
        name: "immersive home",
        view: |s, _| home(s, HomeDesign::Immersive),
        draft: |s| &mut s.home.start_chat.draft,
        input: "new-chat-draft",
        face: "new-chat-composer",
        send: "Send",
    },
];

fn runtime(surface: &Surface) -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), surface.view, WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn write(rt: &mut Runtime<State>, surface: &Surface, text: &str) {
    rt.update(|s, _| (surface.draft)(s).replace_text(text));
    rt.settle_all();
    rt.frame(FRAME);
}

fn bounds(rt: &Runtime<State>, key: &str) -> Result<[f32; 4], String> {
    rt.presented(key)
        .map(|(bounds, _)| bounds)
        .ok_or_else(|| format!("missing {key}"))
}

fn bottom(bounds: [f32; 4]) -> f32 {
    bounds[1] + bounds[3]
}

#[test]
fn a_word_wider_than_the_composer_wraps_and_the_composer_grows() -> Result<(), String> {
    for surface in &SURFACES {
        let mut rt = runtime(surface);
        let empty = bounds(&rt, surface.face)?;
        write(&mut rt, surface, &"a".repeat(LONG_WORD));
        let face = bounds(&rt, surface.face)?;
        let input = bounds(&rt, surface.input)?;
        assert!(face[3] > empty[3], "{}: {face:?} {empty:?}", surface.name);
        assert!(input[2] <= face[2], "{}: {input:?} {face:?}", surface.name);
        assert!(
            bottom(bounds(&rt, VIEWPORT)?) <= bounds(&rt, surface.send)?[1] + TOLERANCE,
            "{}",
            surface.name
        );
        write(&mut rt, surface, "");
        let cleared = bounds(&rt, surface.face)?;
        assert!(
            (cleared[3] - empty[3]).abs() < TOLERANCE,
            "{}",
            surface.name
        );
    }
    Ok(())
}

#[test]
fn a_draft_past_the_line_limit_scrolls_above_the_toolbar() -> Result<(), String> {
    for surface in &SURFACES {
        let mut rt = runtime(surface);
        press(&mut rt, surface.input);
        write(&mut rt, surface, &"a".repeat(ENDLESS_WORD));
        let viewport = bounds(&rt, VIEWPORT)?;
        let send = bounds(&rt, surface.send)?;
        assert!(
            viewport[3] >= MAX_TEXT_HEIGHT,
            "{}: {viewport:?}",
            surface.name
        );
        assert!(
            bounds(&rt, surface.input)?[3] > viewport[3],
            "{}",
            surface.name
        );
        assert!(
            bottom(viewport) <= send[1] + TOLERANCE,
            "{}: {viewport:?} {send:?}",
            surface.name
        );
        assert!(
            bottom(send) <= bottom(bounds(&rt, surface.face)?),
            "{}: {send:?}",
            surface.name
        );
    }
    Ok(())
}

#[test]
fn typing_past_the_line_limit_keeps_the_end_of_the_draft_in_view() -> Result<(), String> {
    for surface in &SURFACES {
        let mut rt = runtime(surface);
        press(&mut rt, surface.input);
        rt.paste("a".repeat(ENDLESS_WORD));
        rt.settle_all();
        rt.frame(FRAME);
        let input = bounds(&rt, surface.input)?;
        let viewport = bounds(&rt, VIEWPORT)?;
        assert!(input[1] < viewport[1], "{}: {input:?}", surface.name);
        assert!(
            (bottom(input) - bottom(viewport)).abs() < TOLERANCE,
            "{}: {input:?} {viewport:?}",
            surface.name
        );
    }
    Ok(())
}
