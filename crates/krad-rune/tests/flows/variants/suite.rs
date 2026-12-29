use super::adapter::{Mirror, Target};
use super::*;
use crate::test_support::press;
use krad_domain::{
    AgentPreset, ChangedLines, DiffSummary, EnvironmentName, GroupId, ProjectTask, TaskSource,
    TestOutcome, TestVerdict, VariantRunId, VariantSpec, VariantStatus, VariantWorktree,
    VariantsOrder, WinnerOutcome,
};
use krad_protocol::{VariantAct, VariantCommand};
use rune::{Env, Key, KeyEvent, Runtime};
use std::{
    path::PathBuf,
    time::{Duration, Instant, UNIX_EPOCH},
};

const ENV: &str = "local";
const LOCKED: &str = "Profile in use · Read only";

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn task() -> ProjectTask {
    ProjectTask {
        source: TaskSource::Cargo,
        name: "cargo test".to_owned(),
        program: "cargo".to_owned(),
        args: vec!["test".to_owned()],
    }
}

fn sample() -> Environment {
    let mut env = Environment {
        id: ENV.to_owned(),
        ..Environment::default()
    };
    let spec = VariantSpec::new(AgentPreset::ClaudeCode, None, None);
    for prompt in ["First task", "Second task"] {
        let order = VariantsOrder {
            prompt: prompt.to_owned(),
            variants: vec![spec.clone(); 4],
            test: Some(task()),
        };
        let started = env
            .variants
            .start(GroupId(1), PathBuf::from("/project"), order, UNIX_EPOCH);
        assert!(started.is_ok());
        let Some(run) = started.ok().and_then(|id| env.variants.run_mut(id)) else {
            continue;
        };
        let name = |id: u32| format!("variants-{}-{id}", run.id.0);
        for v in &mut run.variants {
            v.status = VariantStatus::Finished;
            v.worktree = Some(VariantWorktree {
                path: PathBuf::from("/project.worktrees").join(name(v.id.0)),
                branch: name(v.id.0),
                group: GroupId(10 + u64::from(v.id.0)),
            });
        }
        let v = &mut run.variants[1];
        v.terminal = Some(krad_domain::TerminalId(17));
        v.test = Some(TestOutcome::new(
            TestVerdict::Passed,
            Duration::from_secs(2),
            "Test successful",
        ));
        v.status = VariantStatus::Tested {
            verdict: TestVerdict::Passed,
        };
        v.diff = Some(DiffSummary::new(vec![ChangedLines {
            path: "src/lib.rs".into(),
            added: 10,
            removed: 2,
        }]));
        run.variants[3].status = VariantStatus::Working;
    }
    env
}

fn mirror(env: &Environment) -> Mirror {
    Mirror {
        environment: env.id.clone(),
        groups: vec![Target {
            id: GroupId(1),
            name: "project".to_owned(),
            root: PathBuf::from("/project"),
        }],
        runs: env.variants.clone(),
    }
}

fn empty() -> Environment {
    Environment {
        local: true,
        id: ENV.to_owned(),
        ..Environment::default()
    }
}

fn scene(width: f32, saved: bool) -> Runtime<State> {
    let render = if saved {
        |s: &State, cx: &mut rune::Cx<State>| {
            row().w_full().h_full().child(view(
                &s.home.variants,
                &s.home.bridge,
                &sample(),
                cx.window_size().0,
            ))
        }
    } else {
        |s: &State, cx: &mut rune::Cx<State>| {
            row().w_full().h_full().child(view(
                &s.home.variants,
                &s.home.bridge,
                &empty(),
                cx.window_size().0,
            ))
        }
    };
    let mut rt = Runtime::new(
        State::default(),
        render,
        (width, 720.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn connected(width: f32) -> Runtime<State> {
    let mut rt = scene(width, true);
    rt.state
        .home
        .variants
        .apply(Update::Loaded(vec![mirror(&sample())]), Instant::now());
    rt.invalidate();
    rt.frame(0.);
    rt
}

fn feed(rt: &mut Runtime<State>, update: Update) {
    rt.state.home.variants.apply(update, Instant::now());
    rt.invalidate();
    rt.frame(0.);
}

fn answer(rt: &mut Runtime<State>, ticket: Ticket, result: Result<(), String>) {
    feed(rt, Update::Answered { ticket, result });
}

fn command(act: VariantAct) -> VariantCommand {
    VariantCommand {
        environment: EnvironmentName::new(ENV.to_owned()),
        act,
    }
}

fn decided(winner: u32) -> krad_domain::VariantRuns {
    let mut runs = sample().variants;
    if let Some(run) = runs.run_mut(VariantRunId(2)) {
        if let Ok(plan) = run.begin_pick(VariantId(winner), WinnerOutcome::ApplyOntoBase) {
            run.record_pick(&plan);
        }
    }
    runs
}

fn changed(runs: krad_domain::VariantRuns) -> Update {
    Update::Changed {
        environment: ENV.to_owned(),
        changes: vec![adapter::Change::Runs(runs)],
    }
}

#[test]
fn picking_a_winner_sends_one_pick_and_waits_for_the_runtime_to_record_it() -> TestResult {
    let mut rt = connected(1440.);
    for id in 1..=4 {
        let frame = rt.presented(&format!("attempt-{id}"));
        assert!(frame.is_some_and(|([x, _, w, _], _)| x >= 0. && w > 300. && x + w <= 1440.));
    }
    press(&mut rt, "keep-B");
    assert_eq!(rt.state.home.variants.staged, Some(VariantId(2)));
    assert_eq!(rt.state.home.variants.take_request(), None);
    assert!(rt.find("confirm-pick").is_some());
    press(&mut rt, "cancel-pick");
    assert_eq!(rt.state.home.variants.staged, None);
    assert!(rt.find("toast").is_none());
    for _ in 0..45 {
        rt.frame(1. / 60.);
    }

    press(&mut rt, "keep-B");
    press(&mut rt, "confirm-pick");
    let Request {
        ticket,
        command: sent,
    } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no pick was sent")?;
    assert_eq!(
        sent,
        command(VariantAct::Apply {
            run: VariantRunId(2),
            winner: VariantId(2),
        })
    );
    assert!(rt.find("toast-busy").is_some());
    press(&mut rt, "keep-B");
    assert_eq!(rt.state.home.variants.take_request(), None);

    answer(&mut rt, ticket, Ok(()));
    assert!(rt.find("toast-busy").is_some());
    assert!(rt.state.home.variants.notice.is_none());

    feed(&mut rt, changed(decided(2)));
    assert_eq!(
        rt.state.home.variants.notice,
        Some(Notice::Picked {
            environment: ENV.to_owned(),
            run: VariantRunId(2),
        })
    );
    assert!(rt.find("toast-picked").is_some());
    assert!(rt.find("retest-B").is_none());
    press(&mut rt, "dismiss-notice");
    assert!(rt.find("toast-picked").is_none());
    Ok(())
}

#[test]
fn a_refused_pick_reports_the_runtime_message_and_frees_the_view() -> TestResult {
    let mut rt = connected(1440.);
    press(&mut rt, "keep-A");
    press(&mut rt, "keep-A");
    let Request { ticket, .. } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no pick was sent")?;
    answer(&mut rt, ticket, Err("This run already has a winner".into()));
    assert_eq!(
        rt.state.home.variants.notice,
        Some(Notice::Failed("This run already has a winner".into()))
    );
    assert!(rt.find("toast-failed").is_some());
    press(&mut rt, "keep-C");
    assert_eq!(rt.state.home.variants.staged, Some(VariantId(3)));
    Ok(())
}

#[test]
fn an_unrecorded_pick_expires_with_a_warning() -> TestResult {
    let mut rt = connected(1440.);
    press(&mut rt, "keep-B");
    press(&mut rt, "keep-B");
    let Request { ticket, .. } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no pick was sent")?;
    let sent = Instant::now();
    rt.state.home.variants.apply(
        Update::Answered {
            ticket,
            result: Ok(()),
        },
        sent,
    );
    rt.state.home.variants.expire(sent + CONFIRM_TIMEOUT / 2);
    assert!(rt.state.home.variants.busy.is_some());
    rt.state.home.variants.expire(sent + CONFIRM_TIMEOUT);
    assert!(rt.state.home.variants.busy.is_none());
    assert!(matches!(
        rt.state.home.variants.notice,
        Some(Notice::Failed(_))
    ));
    Ok(())
}

#[test]
fn unfinished_variants_cannot_win_and_a_locked_profile_blocks_every_action() {
    let mut rt = connected(1440.);
    press(&mut rt, "keep-D");
    assert_eq!(rt.state.home.variants.staged, None);

    let mut rt = scene(1440., true);
    press(&mut rt, "keep-B");
    assert_eq!(rt.state.home.variants.staged, None);

    let mut rt = connected(1440.);
    rt.state.home.variants.set_read_only(LOCKED);
    rt.invalidate();
    rt.frame(0.);
    assert!(rt.find("variants-status").is_some());
    press(&mut rt, "keep-B");
    press(&mut rt, "retest-B");
    assert_eq!(rt.state.home.variants.staged, None);
    assert_eq!(rt.state.home.variants.take_request(), None);
    assert_eq!(rt.state.home.variants.link, Link::ReadOnly(LOCKED.into()));

    rt.state.home.variants.reconnect();
    assert_eq!(rt.state.home.variants.link, Link::Connecting);
}

#[test]
fn losing_the_runtime_mid_request_reports_it() {
    let mut rt = connected(1440.);
    press(&mut rt, "retest-B");
    assert!(rt.state.home.variants.take_request().is_some());
    rt.state.home.variants.set_read_only(LOCKED);
    assert!(rt.state.home.variants.busy.is_none());
    assert!(matches!(
        rt.state.home.variants.notice,
        Some(Notice::Failed(_))
    ));
}

#[test]
fn retest_waits_until_the_variant_changes() -> TestResult {
    let mut rt = connected(1440.);
    press(&mut rt, "retest-B");
    let Request {
        ticket,
        command: sent,
    } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no retest was sent")?;
    assert_eq!(
        sent,
        command(VariantAct::Retest {
            run: VariantRunId(2),
            variant: VariantId(2),
        })
    );
    answer(&mut rt, ticket, Ok(()));
    feed(&mut rt, changed(sample().variants));
    assert!(rt.state.home.variants.busy.is_some());
    let mut runs = sample().variants;
    if let Some(v) = runs
        .run_mut(VariantRunId(2))
        .and_then(|run| run.variant_mut(VariantId(2)))
    {
        v.status = VariantStatus::Testing;
    }
    feed(&mut rt, changed(runs));
    assert!(rt.state.home.variants.busy.is_none());
    assert!(rt.state.home.variants.notice.is_none());
    Ok(())
}

#[test]
fn open_diff_hands_over_the_variant_worktree() {
    let mut rt = connected(1440.);
    press(&mut rt, "diff-B");
    assert_eq!(
        rt.state.home.variants.take_open(),
        Some(OpenChanges {
            terminal: Some(krad_domain::TerminalId(17)),
            environment: ENV.to_owned(),
            group: GroupId(12),
            root: PathBuf::from("/project.worktrees/variants-2-2"),
        })
    );
    feed(&mut rt, changed(decided(2)));
    press(&mut rt, "diff-B");
    assert_eq!(
        rt.state.home.variants.take_open(),
        Some(OpenChanges {
            terminal: None,
            environment: ENV.to_owned(),
            group: GroupId(1),
            root: PathBuf::from("/project"),
        })
    );
}

#[test]
fn run_navigation_and_narrow_layout_stay_per_environment() {
    let mut rt = connected(1440.);
    press(&mut rt, "variants-older");
    let current = |rt: &Runtime<State>| {
        let env = sample();
        let model = &rt.state.home.variants;
        model
            .current(&env, model.runs(&env))
            .map(|(r, f, s)| (r.id, f, s))
    };
    assert_eq!(current(&rt), Some((VariantRunId(1), None, None)));
    press(&mut rt, "variants-newer");
    assert_eq!(current(&rt), Some((VariantRunId(2), None, None)));

    let mut rt = connected(520.);
    press(&mut rt, "switch-2");
    assert!(rt
        .presented("attempt-2")
        .is_some_and(|([x, _, w, _], _)| x >= 0. && w > 300. && x + w <= 520.));
    assert_eq!(rt.state.home.variants.focus, Some(VariantId(2)));
    let mut env = sample();
    env.id = "remote".into();
    let model = &rt.state.home.variants;
    assert_eq!(
        model
            .current(&env, model.runs(&env))
            .map(|(_, f, s)| (f, s)),
        Some((None, None))
    );
    let empty = Environment::default();
    assert!(model.current(&empty, model.runs(&empty)).is_none());
}

fn type_prompt(rt: &mut Runtime<State>, text: &str) {
    type_in(rt, "variant-prompt", text);
}

fn type_in(rt: &mut Runtime<State>, key: &str, text: &str) {
    press(rt, key);
    rt.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.);
}

#[test]
fn the_launcher_starts_a_run_in_the_chosen_project_and_keeps_the_draft_on_refusal() -> TestResult {
    let env = empty();
    let mut rt = scene(1200., false);
    type_prompt(&mut rt, "Redesign the picker");
    press(&mut rt, "start-variant-run");
    assert_eq!(rt.state.home.variants.take_request(), None);

    feed(&mut rt, Update::Loaded(vec![mirror(&env)]));
    press(&mut rt, "variant-harness-opencode");
    press(&mut rt, "start-variant-run");
    let Request {
        ticket,
        command: sent,
    } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no run was started")?;
    let specs = [
        AgentPreset::ClaudeCode,
        AgentPreset::Codex,
        AgentPreset::Opencode,
    ]
    .map(|harness| VariantSpec::new(harness, None, None));
    let order = VariantsOrder::new("Redesign the picker", specs.to_vec(), None);
    assert_eq!(
        Ok(sent),
        order.map(|order| command(VariantAct::Run {
            group: GroupId(1),
            order: Box::new(order),
        }))
    );
    answer(
        &mut rt,
        ticket,
        Err("Variants need a group inside a git repository".into()),
    );
    assert_eq!(rt.state.home.variants.draft.text, "Redesign the picker");
    assert!(rt.find("toast-failed").is_some());

    press(&mut rt, "start-variant-run");
    let Request { ticket, .. } = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("no run was started")?;
    answer(&mut rt, ticket, Ok(()));
    assert_eq!(rt.state.home.variants.draft.text, "");
    Ok(())
}

#[test]
fn formatting_helpers_produce_compact_badges_tokens_and_ages() {
    assert_eq!(badge_letter(0), "A");
    assert_eq!(badge_letter(3), "D");
    assert_eq!(format::format_tokens(850), "850");
    assert_eq!(format::format_tokens(1_500), "1.5k");
    assert_eq!(format::format_tokens(298_000), "298k");
    assert_eq!(format::format_tokens(1_200_000), "1.2M");
    let now = UNIX_EPOCH + Duration::from_mins(12);
    assert_eq!(format_relative(UNIX_EPOCH, now), "started 12 min ago");
    assert_eq!(
        format_relative(now - Duration::from_secs(20), now),
        "started just now"
    );
    assert_eq!(plural(1, "worktree", "worktrees"), "1 worktree");
}

#[test]
fn variant_models_reach_the_order_and_invalid_ids_block_submission() -> TestResult {
    let mut rt = scene(1200., false);
    rt.state.home.bridge =
        crate::runtime::bridge::Bridge::with_test_offer(AgentPreset::Codex, "model-a");
    feed(&mut rt, Update::Loaded(vec![mirror(&empty())]));
    type_prompt(&mut rt, "Compare these");
    press(&mut rt, "attempt-1-list");
    assert_eq!(
        rt.state.home.variants.listing(&empty()),
        Some(AgentPreset::Codex)
    );
    press(&mut rt, "attempt-1-offer-1");
    assert_eq!(rt.state.home.variants.listing(&empty()), None);
    type_in(&mut rt, "attempt-0-model", "model-b");
    press(&mut rt, "variant-harness-opencode");
    type_in(&mut rt, "attempt-2-model", "missing-provider");
    assert!(!rt.state.home.variants.can_start());
    press(&mut rt, "start-variant-run");
    assert!(rt.state.home.variants.take_request().is_none());
    press(&mut rt, "attempt-2-list");
    press(&mut rt, "attempt-2-offer-0");
    assert!(rt.state.home.variants.can_start());
    press(&mut rt, "start-variant-run");
    let request = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("missing request")?;
    let VariantAct::Run { order, .. } = request.command.act else {
        return Err("wrong command".into());
    };
    assert_eq!(order.prompt, "Compare these");
    assert_eq!(
        order
            .variants
            .iter()
            .map(|spec| (
                spec.harness,
                spec.model.as_ref().map(krad_domain::ModelId::as_str)
            ))
            .collect::<Vec<_>>(),
        [
            (AgentPreset::ClaudeCode, Some("model-b")),
            (AgentPreset::Codex, Some("model-a")),
            (AgentPreset::Opencode, None)
        ]
    );
    Ok(())
}

#[test]
fn opening_from_home_seeds_only_an_empty_variant_draft() {
    let mut model = Model::default();
    model.begin("From Home");
    assert!(model.launching);
    assert_eq!(model.draft.text, "From Home");
    model.draft.replace_text_recorded("Local edits");
    model.begin("Another task");
    assert_eq!(model.draft.text, "Local edits");
    assert!(model.take_request().is_none());
}

#[test]
fn repeated_harnesses_keep_their_own_models_after_removing_a_neighbor() -> TestResult {
    let mut rt = scene(1200., false);
    feed(&mut rt, Update::Loaded(vec![mirror(&empty())]));
    type_prompt(&mut rt, "Compare models");
    press(&mut rt, "variant-harness-codex");
    press(&mut rt, "variant-harness-claude");
    assert_eq!(
        rt.state.home.variants.attempts.len(),
        krad_domain::MAX_VARIANTS
    );
    type_in(&mut rt, "attempt-1-model", "first");
    type_in(&mut rt, "attempt-2-model", "second");
    press(&mut rt, "attempt-0-remove");
    press(&mut rt, "attempt-3-remove");
    press(&mut rt, "start-variant-run");
    let request = rt
        .state
        .home
        .variants
        .take_request()
        .ok_or("missing request")?;
    let VariantAct::Run { order, .. } = request.command.act else {
        return Err("wrong command".into());
    };
    assert_eq!(order.variants.len(), 2);
    for (spec, name) in order.variants.iter().zip(["first", "second"]) {
        assert_eq!(spec.harness, AgentPreset::Codex);
        assert_eq!(
            spec.model.as_ref().map(krad_domain::ModelId::as_str),
            Some(name)
        );
    }
    Ok(())
}

#[test]
fn long_words_wrap_and_grow_the_prompt_and_the_instructions_inside_the_form() -> TestResult {
    let mut rt = scene(1200., false);
    for (key, resting) in [("variant-prompt", 96.), ("attempt-0-instruction", 32.)] {
        let [_, _, _, empty] = rt.presented(key).ok_or("missing field")?.0;
        assert!((empty - resting).abs() < 0.5, "{key}: {empty}");
        type_in(&mut rt, key, &"a".repeat(300));
        rt.settle_all();
        rt.frame(0.);
        let [x, y, width, height] = rt.presented(key).ok_or("missing field")?.0;
        let [form_x, _, form_width, _] = rt.presented("variant-form").ok_or("missing form")?.0;
        assert!(height > empty, "{key}: {height} {empty}");
        assert!(x >= form_x && x + width <= form_x + form_width, "{key}");
        let [_, next, _, _] = rt.presented("attempt-1").ok_or("missing attempt")?.0;
        assert!(y + height <= next, "{key}: {y} {height} {next}");
    }
    Ok(())
}

#[test]
fn a_long_model_id_stays_on_one_line_inside_its_row() -> TestResult {
    let mut rt = scene(1200., false);
    let before = rt.presented("attempt-0-model").ok_or("missing field")?.0;
    type_in(&mut rt, "attempt-0-model", &"a".repeat(300));
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: rune::Mods::default(),
    });
    rt.settle_all();
    rt.frame(0.);
    let after = rt.presented("attempt-0-model").ok_or("missing field")?.0;
    assert_eq!(before, after);
    let model = rt.state.home.variants.attempts[0]
        .model()
        .map_err(|_| "invalid model")?
        .ok_or("missing model")?;
    assert_eq!(model.as_str(), "a".repeat(300));
    Ok(())
}

#[test]
fn separate_instructions_follow_attempts_and_clear_only_after_acceptance() -> TestResult {
    let mut rt = scene(1200., false);
    feed(&mut rt, Update::Loaded(vec![mirror(&empty())]));
    type_prompt(&mut rt, "Fix the parser");
    type_in(&mut rt, "attempt-0-instruction", "Removed");
    type_in(&mut rt, "attempt-1-instruction", "  Keep the API  ");
    press(&mut rt, "variant-harness-codex");
    press(&mut rt, "attempt-0-remove");
    type_in(&mut rt, "attempt-2-instruction", "   ");
    for accept in [false, true] {
        press(&mut rt, "start-variant-run");
        let request = rt.state.home.variants.take_request().ok_or("missing run")?;
        let VariantAct::Run { order, .. } = request.command.act else {
            return Err("wrong command".into());
        };
        assert_eq!(order.variants.len(), 2);
        assert_eq!(
            VariantsOrder::brief(&order.prompt, &order.variants[0]),
            "Fix the parser\n\nKeep the API"
        );
        assert_eq!(
            VariantsOrder::brief(&order.prompt, &order.variants[1]),
            "Fix the parser"
        );
        assert!(rt.find("attempt-1-instruction").is_none());
        answer(
            &mut rt,
            request.ticket,
            if accept {
                Ok(())
            } else {
                Err("Try again".into())
            },
        );
    }
    assert!(rt
        .state
        .home
        .variants
        .attempts
        .iter()
        .all(|item| item.instruction.text.is_empty()));
    Ok(())
}

#[test]
fn confirmed_runs_mount_only_the_winner_and_keep_long_instructions_bounded() -> TestResult {
    for width in [520., 1440.] {
        let mut rt = connected(width);
        let mut runs = decided(2);
        let run = runs.run_mut(VariantRunId(2)).ok_or("missing run")?;
        run.variants[1].spec.instruction = Some("long instruction ".repeat(600));
        feed(&mut rt, changed(runs));
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        assert!(rt
            .presented("instruction-2")
            .is_some_and(|([_, _, _, h], _)| h > 0. && h <= 64.));
        assert!(rt.presented("attempt-1").is_none());
        assert!(rt.find("switch-1").is_none());
    }
    Ok(())
}

mod checks;
