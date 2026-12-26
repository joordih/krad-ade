use super::{
    custom::{CUSTOM_INPUT, PROBLEM},
    *,
};
use crate::test_support::press;
use krad_domain::{ContextSize, Kraddie};
use krad_protocol::{KraddieState, KraddiesSnapshot};
use rune::{Env, KeyEvent, Runtime};

const KEPT_DRAFT: &str = "Keep this draft";

fn runtime(render: fn(&State, &mut rune::Cx<State>) -> El) -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        render,
        (1120., 848.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.);
}

fn with_draft(render: fn(&State, &mut rune::Cx<State>) -> El) -> Runtime<State> {
    let mut rt = runtime(render);
    rt.state.home.start_chat.draft.replace_text(KEPT_DRAFT);
    rt.frame(0.);
    rt
}

fn assert_draft_kept(rt: &Runtime<State>) {
    let text = &rt.state.home.start_chat.draft.text;
    assert!(text.contains(KEPT_DRAFT), "{text}");
}

fn default_view(s: &State, _: &mut rune::Cx<State>) -> El {
    view(&s.home.start_chat, "Project", false, None)
}

fn custom_models_view(s: &State, _: &mut rune::Cx<State>) -> El {
    let offers = [ModelOffer {
        value: "anthropic/claude-custom-1".to_owned(),
        name: "Claude Custom 1".to_owned(),
        context: Some(ContextSize::OneMillion),
        ..ModelOffer::default()
    }];
    view_with_models(&s.home.start_chat, "Project", &offers, false, None)
}

#[test]
fn typing_a_multiline_draft_does_not_send_it() {
    let mut rt = runtime(default_view);
    press(&mut rt, DRAFT);
    for (key, shift) in [
        (Key::Text("One".into()), false),
        (Key::Enter, true),
        (Key::Text("Two".into()), false),
    ] {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        });
        rt.frame(0.);
    }
    assert_eq!(rt.state.home.start_chat.draft.text, "One\nTwo");
    assert!(rt.state.home.start_chat.can_start(false));
    assert!(!rt.state.home.start_chat.can_start(true));
}

#[test]
fn pickers_update_harness_model_and_permission_without_hiding_templates() {
    let mut rt = runtime(custom_models_view);
    assert_eq!(
        rt.state.home.start_chat.permission_mode,
        PermissionMode::Manual
    );
    press(&mut rt, "Choose harness");
    assert!(rt.find("Templates").is_none());
    assert!(rt.find("Lead with workers").is_some());
    press(&mut rt, &Kind::Harness.option_key(1));
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::Codex);
    assert!(rt.state.home.start_chat.choice.is_none());

    press(&mut rt, "Choose model");
    press(&mut rt, &Kind::Model.option_key(1));
    assert_eq!(
        rt.state
            .home
            .start_chat
            .choice
            .as_ref()
            .map(ModelId::as_str),
        Some("anthropic/claude-custom-1")
    );

    press(&mut rt, "Choose permission");
    press(&mut rt, &Kind::Permission.option_key(2));
    assert_eq!(
        rt.state.home.start_chat.permission_mode,
        PermissionMode::Auto
    );
}

#[test]
fn templates_fill_prompts_and_record_navigation_intents() {
    let mut rt = runtime(default_view);

    press(&mut rt, "Review my diff");
    assert_eq!(rt.state.home.start_chat.draft.text, REVIEW_PROMPT);

    press(&mut rt, "Lead with workers");
    assert_eq!(rt.state.home.start_chat.draft.text, LEAD_PROMPT);

    press(&mut rt, "Variant run");
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(Intent::Variants)
    );
    assert_eq!(rt.state.home.start_chat.take_intent(), None);

    press(&mut rt, "Command palette");
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(Intent::Palette)
    );
}

#[test]
fn empty_catalog_offers_only_the_default_and_a_custom_id() {
    let mut rt = runtime(default_view);
    press(&mut rt, Kind::Model.trigger());
    assert!(rt.find(&Kind::Model.option_key(0)).is_some());
    assert!(rt.find(&Kind::Model.option_key(1)).is_some());
    assert!(rt.find(&Kind::Model.option_key(2)).is_none());
}

#[test]
fn offered_models_override_defaults() {
    let mut rt = runtime(custom_models_view);
    press(&mut rt, "Choose model");
    press(&mut rt, &Kind::Model.option_key(1));
    assert_eq!(
        rt.state
            .home
            .start_chat
            .choice
            .as_ref()
            .map(ModelId::as_str),
        Some("anthropic/claude-custom-1")
    );
}

#[test]
fn the_kraddie_chip_stays_hidden_even_with_a_saved_kraddie(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = runtime(default_view);
    let kraddie = Kraddie::new("Pixel".parse()?, AgentPreset::Codex);

    rt.update(|s, _| {
        s.home.kraddies.apply_snapshot(KraddiesSnapshot {
            opened_at: None,
            kraddies: vec![KraddieState::new(kraddie)],
            digests: Vec::new(),
        });
    });
    rt.frame(0.);
    assert!(rt.find(KRADDIE_CHIP).is_none());
    Ok(())
}

#[test]
fn arrows_and_enter_choose_a_harness_without_sending_the_draft() {
    let mut rt = with_draft(default_view);
    let current = HARNESSES
        .iter()
        .position(|&h| h == DEFAULT_CHAT_HARNESS)
        .unwrap_or_default();
    let next = (current + 1) % HARNESSES.len();
    press(&mut rt, Kind::Harness.trigger());
    assert_eq!(
        rt.state.home.start_chat.picker,
        Some(Picker {
            kind: Kind::Harness,
            active: current
        })
    );
    key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.home.start_chat.picker.map(|picker| picker.active),
        Some(next)
    );
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.home.start_chat.harness, HARNESSES[next]);
    assert!(rt.state.home.start_chat.picker.is_none());
    assert!(rt.find("start-chat-picker").is_none());
    assert_draft_kept(&rt);
}

#[test]
fn arrows_choose_an_offered_model() {
    let mut rt = with_draft(custom_models_view);
    press(&mut rt, Kind::Model.trigger());
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(
        rt.state
            .home
            .start_chat
            .choice
            .as_ref()
            .map(ModelId::as_str),
        Some("anthropic/claude-custom-1")
    );
    assert_draft_kept(&rt);
}

#[test]
fn escape_closes_a_picker_without_changing_the_choice_or_the_draft() {
    let mut rt = with_draft(default_view);
    press(&mut rt, Kind::Permission.trigger());
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Escape);
    assert!(rt.state.home.start_chat.picker.is_none());
    assert!(rt.find("start-chat-picker").is_none());
    assert_eq!(
        rt.state.home.start_chat.permission_mode,
        PermissionMode::Manual
    );
    assert_draft_kept(&rt);
}

#[test]
fn arrow_on_a_focused_trigger_opens_its_picker_at_the_current_choice() {
    let mut rt = with_draft(default_view);
    press(&mut rt, Kind::Permission.trigger());
    key(&mut rt, Key::Escape);
    key(&mut rt, Key::Down);
    let manual = PERMISSIONS
        .iter()
        .position(|(mode, _, _)| *mode == PermissionMode::Manual);
    assert_eq!(
        rt.state.home.start_chat.picker,
        manual.map(|active| Picker {
            kind: Kind::Permission,
            active
        })
    );
    assert_draft_kept(&rt);
}

#[test]
fn open_picker_retains_keyboard_control_and_enter_never_sends() {
    let mut rt = with_draft(default_view);
    press(&mut rt, Kind::Harness.trigger());
    rt.update(|_, tx| tx.focus(DRAFT, false));
    rt.frame(0.);
    assert!(rt.state.home.start_chat.picker.is_some());
    key(&mut rt, Key::Enter);
    assert!(rt.state.home.start_chat.take_intent().is_none());
    assert_draft_kept(&rt);
}

fn chosen(rt: &Runtime<State>) -> Option<&str> {
    rt.state
        .home
        .start_chat
        .choice
        .as_ref()
        .map(ModelId::as_str)
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    key(rt, Key::Text(text.into()));
}

fn open_custom(rt: &mut Runtime<State>, row: usize) {
    press(rt, Kind::Model.trigger());
    press(rt, &Kind::Model.option_key(row));
    assert_eq!(
        rt.state.home.start_chat.picker,
        Some(Picker {
            kind: Kind::CustomModel,
            active: row
        })
    );
    assert!(rt.find(CUSTOM_INPUT).is_some());
}

#[test]
fn a_custom_id_is_chosen_without_a_catalog() {
    let mut rt = with_draft(default_view);
    open_custom(&mut rt, 1);
    type_text(&mut rt, "my-own-model");
    key(&mut rt, Key::Enter);
    assert_eq!(chosen(&rt), Some("my-own-model"));
    assert!(rt.state.home.start_chat.picker.is_none());
    assert_draft_kept(&rt);

    press(&mut rt, Kind::Model.trigger());
    assert_eq!(
        rt.state.home.start_chat.picker.map(|picker| picker.active),
        Some(1)
    );
}

#[test]
fn an_invalid_custom_id_is_refused_and_keeps_the_choice() {
    let mut rt = with_draft(custom_models_view);
    press(&mut rt, Kind::Model.trigger());
    press(&mut rt, &Kind::Model.option_key(1));
    open_custom(&mut rt, 2);
    rt.update(|s, _| s.home.start_chat.custom.replace_text("two words"));
    rt.frame(0.);
    press(&mut rt, "Use model");
    assert_eq!(
        rt.state.home.start_chat.custom_problem,
        Some(CustomProblem::Invalid)
    );
    assert_eq!(chosen(&rt), Some("anthropic/claude-custom-1"));
    assert!(rt.find(PROBLEM).is_some());

    rt.update(|_, tx| tx.focus(CUSTOM_INPUT, false));
    rt.frame(0.);
    type_text(&mut rt, "x");
    assert_eq!(rt.state.home.start_chat.custom_problem, None);
    assert!(rt.find(PROBLEM).is_none());
    assert_draft_kept(&rt);
}

#[test]
fn opencode_needs_a_provider_in_a_custom_id() {
    let mut rt = runtime(default_view);
    rt.update(|s, _| s.home.start_chat.harness = AgentPreset::Opencode);
    rt.frame(0.);
    open_custom(&mut rt, 1);
    type_text(&mut rt, "model");
    key(&mut rt, Key::Enter);
    assert_eq!(
        rt.state.home.start_chat.custom_problem,
        Some(CustomProblem::MissingProvider)
    );
    assert_eq!(chosen(&rt), None);
    rt.update(|s, _| s.home.start_chat.custom.replace_text("provider/model"));
    rt.frame(0.);
    key(&mut rt, Key::Enter);
    assert_eq!(chosen(&rt), Some("provider/model"));
}

#[test]
fn the_gateway_opens_settings_instead_of_accepting_a_custom_id() {
    let mut rt = with_draft(default_view);
    rt.update(|s, _| s.home.start_chat.harness = AgentPreset::Gateway);
    rt.frame(0.);
    press(&mut rt, Kind::Model.trigger());
    assert!(rt.find(&Kind::Model.option_key(0)).is_some());
    press(&mut rt, &Kind::Model.option_key(1));
    assert!(rt.state.home.opening_gateway());
    assert_draft_kept(&rt);
    assert!(rt.state.home.start_chat.take_intent().is_none());
}

#[test]
fn escape_in_the_custom_id_returns_to_the_models() {
    let mut rt = with_draft(default_view);
    open_custom(&mut rt, 1);
    type_text(&mut rt, "draft-id");
    key(&mut rt, Key::Escape);
    assert_eq!(
        rt.state.home.start_chat.picker,
        Some(Picker {
            kind: Kind::Model,
            active: 1
        })
    );
    assert_eq!(chosen(&rt), None);
    assert_eq!(rt.state.home.start_chat.custom.text, "");
    assert_draft_kept(&rt);
}

#[test]
fn the_default_row_returns_to_the_harness_default() {
    let mut rt = runtime(custom_models_view);
    press(&mut rt, Kind::Model.trigger());
    press(&mut rt, &Kind::Model.option_key(1));
    assert_eq!(chosen(&rt), Some("anthropic/claude-custom-1"));
    press(&mut rt, Kind::Model.trigger());
    assert_eq!(
        rt.state.home.start_chat.picker.map(|picker| picker.active),
        Some(1)
    );
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Enter);
    assert_eq!(chosen(&rt), None);
}

#[test]
fn switching_harness_drops_the_model_of_the_previous_one() {
    let mut rt = runtime(default_view);
    open_custom(&mut rt, 1);
    type_text(&mut rt, "kept-for-claude");
    key(&mut rt, Key::Enter);
    assert_eq!(chosen(&rt), Some("kept-for-claude"));

    press(&mut rt, Kind::Harness.trigger());
    press(&mut rt, &Kind::Harness.option_key(1));
    assert_eq!(rt.state.home.start_chat.harness, AgentPreset::Codex);
    assert_eq!(chosen(&rt), None);

    press(&mut rt, Kind::Harness.trigger());
    press(&mut rt, &Kind::Harness.option_key(1));
    assert_eq!(chosen(&rt), None);
}

#[test]
fn moving_across_the_model_list_does_not_rebuild_the_window() {
    use std::cell::Cell;
    thread_local! { static BUILDS: Cell<usize> = const { Cell::new(0) }; }
    let mut rt = runtime(|s, cx| {
        BUILDS.set(BUILDS.get() + 1);
        custom_models_view(s, cx)
    });
    press(&mut rt, "Choose model");
    rt.settle_all();
    rt.frame(0.);
    BUILDS.set(0);
    for index in [1, 2, 0, 1] {
        let point = rt.find(&Kind::Model.option_key(index));
        assert!(point.is_some());
        let (x, y) = point.unwrap_or_default();
        rt.pointer_move(x, y);
        rt.frame(0.);
    }
    assert_eq!(BUILDS.get(), 0);
    press(&mut rt, &Kind::Model.option_key(1));
    assert_eq!(chosen(&rt), Some("anthropic/claude-custom-1"));
}

#[test]
fn image_tray_filters_limits_and_removes_files_without_losing_text() {
    let mut rt = runtime(default_view);
    press(&mut rt, DRAFT);
    rt.paste_content(rune::ClipboardContent::new("caption"));
    rt.frame(0.);
    let point = rt.find("new-chat-composer");
    let mut files = vec![std::path::PathBuf::from("ignore.txt")];
    files.extend(
        (0..=crate::runtime::bridge::MAX_IMAGES)
            .map(|i| std::path::PathBuf::from(format!("{i}.png"))),
    );
    rt.drop_files(files, point);
    rt.frame(0.);
    assert!(rt.find("new-image-problem").is_some());
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "remove-new-image-0");
    assert!(rt.find("new-image-problem").is_none());
    let offers = rt.state.home.start_chat.take_images();
    assert_eq!(offers.len(), crate::runtime::bridge::MAX_IMAGES - 1);
    assert_eq!(
        offers[0],
        crate::features::chat::Offer::File("1.png".into())
    );
    let text = rt.state.home.start_chat.outgoing_text();
    assert!(text.starts_with("caption [Image #1: 1.png] [Image #2: 2.png] "));
}

#[test]
fn native_selection_preserves_the_home_draft_and_ignores_a_stale_picker(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = with_draft(default_view);
    press(&mut rt, "new-chat-attach");
    let (kind, options) = rt.file_dialog().ok_or("missing image dialog")?;
    assert_eq!(kind, rune::FileDialogKind::Open);
    assert!(rt.file_dialog_multiple());
    assert_eq!(
        options.filters[0].1,
        crate::features::chat::IMAGE_EXTENSIONS
    );
    rt.resolve_file_dialog_files(Some(vec!["first.png".into(), "second.WEBP".into()]))?;
    rt.frame(0.);
    assert!(rt.find("new-image-1").is_some());
    assert_draft_kept(&rt);
    press(&mut rt, "new-chat-attach");
    rt.resolve_file_dialog_files(None)?;
    rt.frame(0.);
    assert_eq!(crate::test_support::focused(&rt).as_deref(), Some(DRAFT));
    assert!(rt.find("new-image-1").is_some());
    press(&mut rt, "new-chat-attach");
    rt.refuse_file_dialog("unavailable");
    rt.frame(0.);
    assert!(rt.find("new-image-problem").is_some());
    assert_draft_kept(&rt);
    press(&mut rt, "new-chat-attach");
    rt.update(|s, _| s.home.start_chat = Model::default());
    rt.resolve_file_dialog_files(Some(vec!["stale.png".into()]))?;
    rt.frame(0.);
    assert_eq!(rt.state.home.start_chat.take_images(), []);
    Ok(())
}

#[test]
fn outside_press_closes_the_menu_and_preserves_the_draft() {
    let mut rt = with_draft(custom_models_view);
    press(&mut rt, "Choose model");
    assert!(rt.find("start-chat-picker").is_some());
    let ([x, y, _, h], _) = rt.presented(DRAFT).unwrap_or_default();
    rt.pointer_down(x + 2., y + h / 2.);
    rt.pointer_up(x + 2., y + h / 2.);
    rt.frame(0.);
    assert!(rt.state.home.start_chat.picker.is_none());
    assert_draft_kept(&rt);
    assert!(rt.state.home.start_chat.take_intent().is_none());
}

fn effort_view(s: &State, cx: &mut rune::Cx<State>) -> El {
    let offers = [ModelOffer {
        value: "opus".to_owned(),
        name: "Opus".to_owned(),
        efforts: vec![Effort::Low, Effort::High],
        ..ModelOffer::default()
    }];
    home_view(
        &s.home.start_chat,
        "Project",
        (&offers, None),
        false,
        None,
        &Stage {
            games: None,
            available: cx.window_size().0,
            height: 720.,
            beta: BetaSettings::default(),
        },
        true,
    )
}

#[test]
fn the_effort_chosen_before_the_first_message_follows_the_model() {
    let mut rt = with_draft(effort_view);
    press(&mut rt, "Choose effort");
    press(&mut rt, "start-effort-4");
    assert_eq!(
        rt.state.home.start_chat.chat_choice(&[]).effort,
        Some(Effort::Max)
    );
    press(&mut rt, "Choose effort");
    rt.state.home.start_chat.choice = ModelId::parse("opus");
    rt.frame(0.);
    press(&mut rt, "Choose effort");
    assert!(rt.find("start-effort-1").is_some());
    assert!(rt.find("start-effort-2").is_none());
    press(&mut rt, "start-effort-0");
    assert_eq!(rt.state.home.start_chat.effort, Some(Effort::Low));
    assert_draft_kept(&rt);
}

#[test]
fn home_controls_stay_apart_with_an_effort_at_every_width() -> Result<(), &'static str> {
    for width in [420., 520., 671., 672., 731., 732., 760., 1120.] {
        let mut state = State::default();
        state.home.start_chat.permission_mode = PermissionMode::BypassPermissions;
        state.home.start_chat.effort = Some(Effort::ExtraHigh);
        state.home.start_chat.choice = ModelId::parse("a-very-long-name-for-a-custom-model");
        let mut rt = Runtime::new(state, effort_view, (width, 848.), Env::new(true, 2.));
        rt.add_static_font(include_bytes!(
            "../../../../../../assets/fonts/Inter-Regular.ttf"
        ));
        rt.set_font_families("Inter", "Inter");
        rt.frame(0.);
        let mut end = 0.;
        for key in [
            "Choose harness",
            "Choose model",
            "Choose effort",
            "Choose permission",
            "Dictate with Whisper",
            "Send",
        ] {
            let (b, _) = rt.presented(key).ok_or("missing control")?;
            assert!(
                b[0] >= end && b[0] + b[2] <= width - 16.,
                "{width} {key} {b:?}"
            );
            end = b[0] + b[2];
        }
    }
    Ok(())
}

#[test]
fn the_palette_button_fits_beside_the_templates_on_every_platform() {
    for platform in [
        rune::KeyPlatform::Mac,
        rune::KeyPlatform::Windows,
        rune::KeyPlatform::Linux,
    ] {
        for width in [388_u16, 480, 508, 559, 560, 705, 706, 720] {
            let width = f32::from(width);
            let mut rt = Runtime::new(
                (width, platform),
                |&(width, platform), _| rune::col().w(width).child(templates(width, platform)),
                (width, 200.),
                Env::new(true, 1.),
            );
            rt.frame(0.);
            let right = rt
                .presented("Command palette")
                .map_or(f32::INFINITY, |(bounds, _)| bounds[0] + bounds[2]);
            assert!(right <= width, "{platform:?} at {width}: {right}");
        }
    }
}
