use super::super::{deck::agent_key, home_view};
use super::*;
use crate::test_support::press;
use krad_domain::{
    AgentPreset, BetaSettings, HomeDesign, ModelId, ModelPickerLayout, PermissionMode,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const PROJECT: &str = "krad";
const TALL: f32 = 848.;
const SHORT: f32 = 360.;

fn offers() -> [ModelOffer; 1] {
    [ModelOffer {
        value: "anthropic/claude-custom-1".to_owned(),
        name: "Claude Custom 1".to_owned(),
        ..ModelOffer::default()
    }]
}

fn draw(s: &State, layout: ModelPickerLayout, (available, height): (f32, f32)) -> El {
    home_view(
        &s.home.start_chat,
        PROJECT,
        (&offers(), None),
        false,
        None,
        &Stage {
            games: Some(&s.home.arcade),
            available,
            height,
            beta: BetaSettings {
                home: HomeDesign::Immersive,
                model_picker: layout,
                ..BetaSettings::default()
            },
        },
        true,
    )
}

fn beside(s: &State, cx: &mut rune::Cx<State>) -> El {
    draw(s, ModelPickerLayout::Side, cx.window_size())
}

fn stacked(s: &State, cx: &mut rune::Cx<State>) -> El {
    draw(s, ModelPickerLayout::Stacked, cx.window_size())
}

fn runtime(
    view: fn(&State, &mut rune::Cx<State>) -> El,
    state: State,
    size: (f32, f32),
) -> Runtime<State> {
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn bounds(rt: &Runtime<State>, key: &str) -> Result<[f32; 4], String> {
    rt.presented(key)
        .map(|(bounds, _)| bounds)
        .ok_or_else(|| format!("missing {key}"))
}

#[test]
fn one_picker_chooses_the_agent_the_model_and_the_effort() {
    let mut rt = runtime(beside, State::default(), (1120., TALL));
    assert!(rt.find("Choose harness").is_none());
    assert!(rt.find("Choose effort").is_none());

    press(&mut rt, Kind::Model.trigger());
    press(&mut rt, &agent_key(1));
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::Codex);
    assert_eq!(
        rt.state.home.start_chat.opened_from(),
        Some(Kind::Model),
        "the models of the new agent stay on screen"
    );

    press(&mut rt, &agent_key(0));
    press(&mut rt, "start-effort-2");
    assert!(rt.state.home.start_chat.effort.is_some());

    press(&mut rt, &Kind::Model.option_key(1));
    let start = &rt.state.home.start_chat;
    assert_eq!(start.opened_from(), None);
    assert_eq!(
        start.choice.as_ref().map(ModelId::as_str),
        Some("anthropic/claude-custom-1")
    );
}

#[test]
fn the_layout_places_the_effort_beside_or_above_the_models() -> Result<(), String> {
    let first = Kind::Model.option_key(0);
    for (view, is_side) in [
        (beside as fn(&State, &mut rune::Cx<State>) -> El, true),
        (stacked, false),
    ] {
        let mut rt = runtime(view, State::default(), (1120., TALL));
        press(&mut rt, Kind::Model.trigger());
        rt.frame(1.);
        let effort = bounds(&rt, "start-effort-track")?;
        let models = bounds(&rt, &first)?;
        assert_eq!(effort[0] >= models[0] + models[2], is_side);
        assert_eq!(effort[1] + effort[3] <= models[1], !is_side);
    }
    let mut narrow = runtime(beside, State::default(), (520., TALL));
    press(&mut narrow, Kind::Model.trigger());
    narrow.frame(1.);
    assert!(bounds(&narrow, "start-effort-track")?[1] < bounds(&narrow, &first)?[1]);
    Ok(())
}

#[test]
fn the_games_span_the_panel_and_step_aside_when_it_is_short() -> Result<(), String> {
    let rt = runtime(beside, State::default(), (1300., TALL));
    let stage = bounds(&rt, "home-arcade")?;
    assert!(stage[0].abs() < 1. && (stage[2] - 1300.).abs() < 1.);
    assert!(stage[1] + stage[3] <= bounds(&rt, "new-chat-headline")?[1]);

    let short = runtime(beside, State::default(), (1300., SHORT));
    assert!(short.find("home-arcade").is_none());
    assert!(short.find("new-chat-composer").is_some());
    Ok(())
}

#[test]
fn playing_from_the_stage_takes_the_keys_until_escape() {
    let mut rt = runtime(beside, State::default(), (1300., TALL));
    press(&mut rt, "home-arcade");
    rt.update(|s, tx| {
        assert_eq!(tx.focused(), Some("home-arcade"));
        let escape = KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        };
        assert!(s.home.arcade.key(&escape, tx));
    });
    rt.frame(0.);
    rt.update(|_, tx| assert_ne!(tx.focused(), Some("home-arcade")));
}

#[test]
fn controls_stay_apart_at_every_width() -> Result<(), String> {
    for width in [388., 420., 520., 671., 760., 1120.] {
        let mut state = State::default();
        state.home.start_chat.permission_mode = PermissionMode::BypassPermissions;
        state.home.start_chat.choice = ModelId::parse("a-very-long-name-for-a-custom-model");
        let mut rt = runtime(beside, state, (width, TALL));
        rt.add_static_font(include_bytes!(
            "../../../../../../../assets/fonts/Inter-Regular.ttf"
        ));
        rt.set_font_families("Inter", "Inter");
        rt.frame(0.);
        let mut end = 0.;
        for key in [
            "new-chat-attach",
            "Choose model",
            "Choose permission",
            "Dictate with Whisper",
            "Send",
        ] {
            let b = bounds(&rt, key)?;
            assert!(
                b[0] >= end && b[0] + b[2] <= width - 16.,
                "{width} {key} {b:?}"
            );
            end = b[0] + b[2];
        }
        for key in ["Review my diff", "Command palette"] {
            let b = bounds(&rt, key)?;
            assert!(b[0] + b[2] <= width, "{width} {key} {b:?}");
        }
    }
    Ok(())
}

#[test]
fn templates_and_the_palette_work_from_the_footer() {
    let mut rt = runtime(beside, State::default(), (1120., TALL));
    press(&mut rt, "Review my diff");
    assert_eq!(rt.state.home.start_chat.draft.text, REVIEW_PROMPT);
    press(&mut rt, "Lead with workers");
    assert_eq!(rt.state.home.start_chat.draft.text, LEAD_PROMPT);
    press(&mut rt, "Variant run");
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(Intent::Variants)
    );
    press(&mut rt, "Command palette");
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(Intent::Palette)
    );
}
