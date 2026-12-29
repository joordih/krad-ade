use super::{model_name, selected_model};
use crate::{
    features::chat::{view_with_meta, ComposerAction, Meta, ModelChoice},
    test_support::press,
    State,
};
use krad_domain::ModelId;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime};

mod growth;

const WINDOW: (f32, f32) = (800., 600.);

fn choice(provider: &str, name: &str, id: &str) -> Option<ModelChoice> {
    Some(ModelChoice {
        provider: provider.into(),
        name: name.into(),
        id: ModelId::parse(id)?,
        context: "200k".into(),
    })
}

fn catalog() -> Vec<ModelChoice> {
    [
        choice("anthropic", "Claude Opus 5.5", "claude-opus-5-5"),
        choice("anthropic", "Claude Sonnet 5.5", "claude-sonnet-5-5"),
        choice("openai", "gpt-5.2 codex", "gpt-5.2-codex"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[test]
fn the_chosen_id_wins_over_the_reported_label() {
    let models = catalog();
    let chosen = ModelId::parse("claude-sonnet-5-5");
    let meta = Meta {
        model_id: chosen.as_ref(),
        model_label: "Claude Opus 5.5",
        models: &models,
        ..Meta::default()
    };
    assert_eq!(selected_model(&meta), Some(1));
    assert_eq!(model_name(&meta, Some(1)), "Claude Sonnet 5.5");
}

#[test]
fn an_unknown_chosen_id_falls_back_to_the_reported_label() {
    let models = catalog();
    let chosen = ModelId::parse("opus");
    let by_name = Meta {
        model_id: chosen.as_ref(),
        model_label: "Claude Opus 5.5",
        models: &models,
        ..Meta::default()
    };
    assert_eq!(selected_model(&by_name), Some(0));
    let by_id = Meta {
        model_label: "gpt-5.2-codex",
        ..by_name
    };
    assert_eq!(selected_model(&by_id), Some(2));
    assert_eq!(model_name(&by_id, selected_model(&by_id)), "gpt-5.2 codex");
}

#[test]
fn an_unlisted_model_shows_its_real_label_before_its_id() {
    let models = catalog();
    let chosen = ModelId::parse("opus");
    let labelled = Meta {
        model_id: chosen.as_ref(),
        model_label: "Claude Opus 4",
        models: &models,
        ..Meta::default()
    };
    assert_eq!(selected_model(&labelled), None);
    assert_eq!(model_name(&labelled, None), "Claude Opus 4");
    let unlabelled = Meta {
        model_label: "",
        ..labelled
    };
    assert_eq!(selected_model(&unlabelled), None);
    assert_eq!(model_name(&unlabelled, None), "opus");
}

fn picker_view(s: &State, model_label: &str) -> El {
    let models = catalog();
    let meta = Meta {
        harness: Some(krad_domain::AgentPreset::ClaudeCode),
        model_label,
        models: &models,
        can_attach: true,
        ..Meta::default()
    };
    view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
}

fn running_sonnet(s: &State, _: &mut Cx<State>) -> El {
    picker_view(s, "Claude Sonnet 5.5")
}

fn running_opus_by_id(s: &State, _: &mut Cx<State>) -> El {
    picker_view(s, "claude-opus-5-5")
}

fn picker_runtime(view: fn(&State, &mut Cx<State>) -> El) -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn the_picker_opens_on_the_running_model_and_toggles_closed() {
    let mut rt = picker_runtime(running_sonnet);
    press(&mut rt, "chat-model");
    assert_eq!(
        rt.state.home.chat.picker,
        Some(crate::features::chat::Picker::Model(1))
    );
    assert!(rt.find("chat-model-picker").is_some());
    press(&mut rt, "chat-model");
    assert!(rt.state.home.chat.picker.is_none());
    assert!(rt.find("chat-model-picker").is_none());
    assert_eq!(rt.state.home.chat.take_action(), None);
}

#[test]
fn hovering_does_not_rebuild_the_chat_and_picking_closes_the_picker() {
    use std::cell::Cell;
    thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
    let mut rt = picker_runtime(|s, cx| {
        BUILDS.set(BUILDS.get() + 1);
        running_opus_by_id(s, cx)
    });
    press(&mut rt, "chat-model");
    assert_eq!(
        rt.state.home.chat.picker,
        Some(crate::features::chat::Picker::Model(0))
    );
    rt.settle_all();
    rt.frame(0.);
    BUILDS.set(0);
    let point = rt.find("chat-model-option-2");
    assert!(point.is_some());
    let (x, y) = point.unwrap_or_default();
    rt.pointer_move(x, y);
    rt.frame(0.);
    assert_eq!(BUILDS.get(), 0);
    assert_eq!(
        rt.state.home.chat.picker,
        Some(crate::features::chat::Picker::Model(0))
    );
    press(&mut rt, "chat-model-option-2");
    assert!(rt.state.home.chat.picker.is_none());
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("gpt-5.2-codex").map(ComposerAction::SetModel)
    );
}

#[test]
fn opening_another_picker_closes_the_model_picker() {
    let mut rt = picker_runtime(running_opus_by_id);
    press(&mut rt, "chat-model");
    assert!(rt.state.home.chat.picker.is_some());
    press(&mut rt, "chat-attach");
    assert!(rt.state.home.chat.picker.is_none());
}

const DRAFT_TEXT: &str = "half written thought";

fn unlisted_view(s: &State, _: &mut Cx<State>) -> El {
    let meta = Meta {
        harness: Some(krad_domain::AgentPreset::Codex),
        model_label: "gpt-5.2",
        ..Meta::default()
    };
    view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
}

fn labelled_without_harness(s: &State, _: &mut Cx<State>) -> El {
    let meta = Meta {
        model_label: "gpt-5.2",
        ..Meta::default()
    };
    view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
}

fn open_unlisted() -> Runtime<State> {
    let mut rt = picker_runtime(unlisted_view);
    rt.update(|s, _| s.home.chat.restore_draft(DRAFT_TEXT.into()));
    rt.frame(0.);
    press(&mut rt, "chat-model");
    rt
}

fn type_custom(rt: &mut Runtime<State>, id: &str) {
    let id = id.to_owned();
    rt.update(move |s, _| s.home.chat.custom_id.replace_text(id));
    rt.frame(0.);
}

fn assert_nothing_sent(rt: &Runtime<State>) {
    assert_eq!(rt.state.home.chat.draft_text(), DRAFT_TEXT);
    assert!(!rt.state.home.chat.pending);
}

#[test]
fn a_known_harness_without_a_list_offers_only_a_custom_id() {
    let rt = open_unlisted();
    assert_eq!(
        rt.state.home.chat.picker,
        Some(crate::features::chat::Picker::Model(0))
    );
    assert!(rt.find("chat-model-picker").is_some());
    assert!(rt.find("chat-model-option-0").is_none());
    assert!(rt.find("chat-model-selection").is_none());
    assert!(rt.find("chat-model-custom").is_some());
    assert_nothing_sent(&rt);
}

#[test]
fn a_model_without_a_known_harness_stays_a_plain_caption() {
    let mut rt = picker_runtime(labelled_without_harness);
    assert!(rt.find("chat-model").is_some());
    press(&mut rt, "chat-model");
    assert!(rt.state.home.chat.picker.is_none());
    assert!(rt.find("chat-model-picker").is_none());
}

#[test]
fn an_invalid_custom_id_is_refused_with_the_domain_rule() {
    let mut rt = open_unlisted();
    type_custom(&mut rt, "gpt 5 turbo!");
    assert!(rt.find("chat-model-custom-note").is_some());
    press(&mut rt, "chat-model-custom-use");
    assert!(rt.state.home.chat.picker.is_some());
    assert_eq!(rt.state.home.chat.take_action(), None);
    assert_nothing_sent(&rt);
}

#[test]
fn using_a_valid_custom_id_sets_the_model_and_keeps_the_draft() {
    let mut rt = open_unlisted();
    type_custom(&mut rt, "  gpt-5.3-codex  ");
    press(&mut rt, "chat-model-custom-use");
    assert!(rt.state.home.chat.picker.is_none());
    assert_eq!(rt.state.home.chat.custom_id.text, "");
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("gpt-5.3-codex").map(ComposerAction::SetModel)
    );
    assert_nothing_sent(&rt);
}

#[test]
fn enter_in_the_custom_id_sets_the_model_without_sending() {
    let mut rt = open_unlisted();
    type_custom(&mut rt, "o4-mini");
    press(&mut rt, "chat-model-custom");
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.);
    assert!(rt.state.home.chat.picker.is_none());
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("o4-mini").map(ComposerAction::SetModel)
    );
    assert_nothing_sent(&rt);
}

#[test]
fn a_listed_picker_also_takes_a_custom_id() {
    let mut rt = picker_runtime(running_sonnet);
    press(&mut rt, "chat-model");
    assert!(rt.find("chat-model-option-0").is_some());
    type_custom(&mut rt, "claude-opus-4-1");
    press(&mut rt, "chat-model-custom-use");
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("claude-opus-4-1").map(ComposerAction::SetModel)
    );
}

#[test]
fn editor_chat_keeps_send_and_all_three_pickers_inside_the_panel() -> Result<(), &'static str> {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| {
            let models = catalog();
            let meta = Meta {
                panel_width: Some(348.),
                harness: Some(krad_domain::AgentPreset::ClaudeCode),
                model_label: "claude-sonnet-5-5",
                models: &models,
                can_attach: true,
                effort: Some(krad_domain::Effort::High),
                efforts: &krad_domain::Effort::ALL,
                permission_mode: Some(krad_domain::PermissionMode::AcceptEdits),
                ..Meta::default()
            };
            view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
        },
        (348., 660.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    let (send, lower) = rt.find("chat-send").ok_or("send")?;
    let (model, upper) = rt.find("chat-model").ok_or("model")?;
    assert!((lower - upper).abs() < 4. && send < 332. && model < 330.);
    let (team, _) = rt.presented("chat-team").ok_or("orchestrator")?;
    let (picker, _) = rt.presented("chat-model").ok_or("model")?;
    assert!(
        picker[0] + picker[2] <= team[0] && team[0] + team[2] <= 332.,
        "{picker:?} {team:?}"
    );
    for (trigger, option) in [
        ("chat-model", "chat-model-option-2"),
        ("chat-effort", "chat-effort-option-0"),
        ("chat-mode", "chat-mode-option-0"),
    ] {
        press(&mut rt, trigger);
        rt.settle_all();
        rt.frame(0.);
        let (x, y) = rt.find(option).ok_or("missing option")?;
        assert!((0. ..348.).contains(&x) && y < upper);
        press(&mut rt, option);
        assert!(rt.state.home.chat.take_action().is_some());
        rt.update(|s, _| {
            s.home.chat.close_popovers();
        });
        rt.frame(0.);
    }
    Ok(())
}

#[test]
fn gateway_only_accepts_a_model_from_its_catalog() {
    let mut rt = picker_runtime(|s, _| {
        let models = catalog();
        let meta = Meta {
            harness: Some(krad_domain::AgentPreset::Gateway),
            models: &models,
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    });
    press(&mut rt, "chat-model");
    assert!(rt.find("chat-model-custom").is_none());
    press(&mut rt, "chat-model-option-1");
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("claude-sonnet-5-5").map(ComposerAction::SetModel)
    );
}

#[test]
fn opencode_requires_the_provider_in_the_open_chat_too() {
    let mut rt = picker_runtime(|s, _| {
        let meta = Meta {
            harness: Some(krad_domain::AgentPreset::Opencode),
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    });
    rt.update(|s, _| s.home.chat.restore_draft(DRAFT_TEXT.into()));
    rt.frame(0.);
    press(&mut rt, "chat-model");
    type_custom(&mut rt, "model");
    press(&mut rt, "chat-model-custom-use");
    assert_eq!(rt.state.home.chat.take_action(), None);
    type_custom(&mut rt, "provider/model");
    press(&mut rt, "chat-model-custom-use");
    assert_eq!(
        rt.state.home.chat.take_action(),
        ModelId::parse("provider/model").map(ComposerAction::SetModel)
    );
    assert_nothing_sent(&rt);
}

#[test]
fn gateway_without_models_links_to_settings_and_preserves_the_message() {
    let mut rt = picker_runtime(|s, _| {
        let meta = Meta {
            harness: Some(krad_domain::AgentPreset::Gateway),
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    });
    rt.state.home.chat.draft.replace_text("Keep this");
    press(&mut rt, "chat-model");
    assert!(rt.state.home.opening_gateway());
    assert_eq!(rt.state.home.chat.draft.text, "Keep this");
    assert!(rt.state.home.chat.take_action().is_none());
}

#[test]
fn clicking_the_draft_dismisses_the_model_list_without_sending() {
    let mut rt = picker_runtime(running_sonnet);
    rt.state.home.chat.draft.replace_text(DRAFT_TEXT);
    press(&mut rt, "chat-model");
    let ([x, y, _, h], _) = rt.presented(super::DRAFT).unwrap_or_default();
    rt.pointer_down(x + 2., y + h / 2.);
    rt.pointer_up(x + 2., y + h / 2.);
    rt.frame(0.);
    assert!(rt.state.home.chat.picker.is_none());
    assert_eq!(rt.state.home.chat.draft.text, DRAFT_TEXT);
    assert_eq!(rt.state.home.chat.take_action(), None);
}

fn editor_toolbar(s: &State, cx: &mut Cx<State>, mode: Option<krad_domain::PermissionMode>) -> El {
    let meta = Meta {
        panel_width: Some(cx.window_size().0),
        harness: Some(krad_domain::AgentPreset::ClaudeCode),
        model_label: &s.home.chat.custom_id.text,
        permission_mode: mode,
        effort: mode.is_none().then_some(krad_domain::Effort::Medium),
        efforts: if mode.is_none() {
            &krad_domain::Effort::ALL
        } else {
            &[]
        },
        can_attach: true,
        ..Meta::default()
    };
    view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
}

#[test]
fn editor_toolbar_adapts_to_the_panel_and_model_name() -> Result<(), &'static str> {
    use krad_domain::PermissionMode::{AcceptEdits, Manual};
    for (width, model, mode, tight) in [
        (380., "Opus 5.5", None, false),
        (380., "gpt-5-codex", Some(Manual), false),
        (380., "gpt-5-codex", Some(AcceptEdits), true),
        (350., "gpt-5-codex", Some(Manual), true),
        (300., "Opus 5.5", None, true),
        (
            380.,
            "very-long-custom-model-id-for-this-project",
            None,
            true,
        ),
        (540., "Claude Sonnet 5.5", None, false),
    ] {
        let mut state = State::default();
        state.home.chat.custom_id.replace_text(model);
        let mut rt = Runtime::new(
            state,
            match mode {
                Some(Manual) => |s, cx| editor_toolbar(s, cx, Some(Manual)),
                Some(AcceptEdits) => |s, cx| editor_toolbar(s, cx, Some(AcceptEdits)),
                _ => |s, cx| editor_toolbar(s, cx, None),
            },
            (width, 660.),
            Env::new(true, 2.),
        );
        rt.add_static_font(include_bytes!(
            "../../../../../../assets/fonts/Inter-Regular.ttf"
        ));
        rt.set_font_families("Inter", "Inter");
        rt.set_strict_keys(true);
        rt.frame(0.);
        let bounds = |key| rt.presented(key).map(|(b, _)| b).ok_or("missing control");
        let send = bounds("chat-send")?;
        let picker = bounds("chat-model")?;
        assert!((picker[1] - send[1]).abs() < 4., "{width} {model}");
        let choice = bounds(if mode.is_some() {
            "chat-mode"
        } else {
            "chat-effort"
        })?;
        assert_eq!(choice[2] < 40., tight, "{width} {model}");
        assert!(picker[2].round() >= 80., "{picker:?}");
        let mut boxes = Vec::new();
        for key in [
            "chat-attach",
            "chat-harness",
            "chat-model",
            "chat-team",
            if mode.is_some() {
                "chat-mode"
            } else {
                "chat-effort"
            },
            "Dictate with Whisper",
            "chat-send",
        ] {
            let b = bounds(key)?;
            assert!(
                b[0] >= 12. && b[0] + b[2] <= width - 12.,
                "{key} {b:?} {width}"
            );
            for other in &boxes {
                let a: &[f32; 4] = other;
                assert!(
                    (a[1] - b[1]).abs() >= 31. || a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0],
                    "{a:?} {b:?}"
                );
            }
            boxes.push(b);
        }
    }
    Ok(())
}

#[test]
fn the_effort_slider_sends_only_the_level_it_is_released_on() -> Result<(), &'static str> {
    let mut rt = picker_runtime(|s, _| {
        let meta = Meta {
            harness: Some(krad_domain::AgentPreset::ClaudeCode),
            effort: Some(krad_domain::Effort::Low),
            efforts: &krad_domain::Effort::ALL,
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    });
    let last = krad_domain::Effort::ALL.len() - 1;
    press(&mut rt, "chat-effort");
    rt.settle_all();
    rt.frame(0.);
    let (from, y) = rt.find("chat-effort-option-0").ok_or("first level")?;
    let (to, _) = rt
        .find(&format!("chat-effort-option-{last}"))
        .ok_or("last level")?;
    rt.pointer_down(from, y);
    rt.frame(0.);
    rt.pointer_move(to, y);
    rt.frame(0.);
    assert_eq!(rt.state.home.chat.take_action(), None);
    rt.pointer_up(to, y);
    rt.frame(0.);
    let highest = krad_domain::Effort::ALL[last];
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetEffort(highest))
    );
    assert!(rt.find("chat-effort-picker").is_some());
    rt.key(KeyEvent {
        key: Key::Left,
        mods: Mods::default(),
    });
    rt.frame(0.);
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetEffort(
            krad_domain::Effort::ALL[last - 1]
        ))
    );
    rt.pointer_down(from, y);
    rt.pointer_up(from, y);
    rt.frame(0.);
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetEffort(krad_domain::Effort::Low))
    );
    Ok(())
}

#[test]
fn a_chat_without_an_effort_still_offers_the_levels_of_its_model() {
    let mut rt = picker_runtime(|s, _| {
        let meta = Meta {
            harness: Some(krad_domain::AgentPreset::ClaudeCode),
            efforts: &[krad_domain::Effort::Low, krad_domain::Effort::High],
            ..Meta::default()
        };
        view_with_meta(&s.home.chat, &[], false, None, &[], &meta)
    });
    press(&mut rt, "chat-effort");
    assert!(rt.find("chat-effort-option-2").is_none());
    press(&mut rt, "chat-effort-option-1");
    assert_eq!(
        rt.state.home.chat.take_action(),
        Some(ComposerAction::SetEffort(krad_domain::Effort::High))
    );
}
