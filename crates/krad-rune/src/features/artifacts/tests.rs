use super::{
    card::card_key,
    compose,
    view::{chip_key, EARLIER, LATER, PAGE, RETRY},
    Edition, Model, News, Painter, Step,
};
use crate::{test_support::press, State};
use krad_domain::{
    ArtifactContent, ArtifactFileMap, ArtifactId, ArtifactInfo, ArtifactVersion, EnvironmentName,
    TerminalId, ToolUseId, ARTIFACT_ENTRY,
};
use krad_protocol::AgentRef;
use rune::{Env, Ime, Runtime};
use std::{
    error::Error,
    time::{Duration, Instant},
};

type TestResult = Result<(), Box<dyn Error>>;

fn chat(terminal: u64) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new("main".into()),
        terminal: TerminalId(terminal),
    }
}

fn info(id: u64, latest: u32) -> Result<ArtifactInfo, krad_domain::InvalidArtifact> {
    Ok(ArtifactInfo {
        id: ArtifactId(id),
        title: format!("Page {id}").parse()?,
        latest: ArtifactVersion(latest),
    })
}

const fn edition(artifact: u64, version: u32) -> Edition {
    Edition {
        artifact: ArtifactId(artifact),
        version: ArtifactVersion(version),
    }
}

fn scene() -> Runtime<State> {
    let mut state = State::default();
    crate::scenes::snapshots::artifacts(&mut state);
    let mut rt = Runtime::new(state, crate::view, crate::WINDOW, Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    rt
}

#[test]
fn a_new_version_shows_itself_unless_an_earlier_one_was_chosen() -> TestResult {
    let mut model = Model::default();
    model.follow(Some(&chat(1)));
    assert_eq!(model.edition(), None);
    model.hear(News::Saved(chat(1), info(1, 1)?));
    assert_eq!(model.wanted(), Some(edition(1, 1)));
    assert_eq!(model.wanted(), None);
    model.hear(News::Saved(chat(1), info(1, 2)?));
    assert_eq!(model.wanted(), Some(edition(1, 2)));
    model.step(Step::Earlier);
    model.hear(News::Saved(chat(1), info(1, 3)?));
    assert_eq!(model.edition(), Some(edition(1, 1)));
    model.step(Step::Later);
    model.step(Step::Later);
    model.hear(News::Saved(chat(1), info(1, 4)?));
    assert_eq!(model.edition(), Some(edition(1, 4)));
    Ok(())
}

#[test]
fn an_open_artifact_stays_when_the_chat_makes_another() -> TestResult {
    let mut model = Model::default();
    model.follow(Some(&chat(1)));
    model.hear(News::Saved(chat(1), info(1, 1)?));
    model.open(ArtifactId(1));
    model.hear(News::Saved(chat(1), info(2, 1)?));
    assert_eq!(model.edition(), Some(edition(1, 1)));
    Ok(())
}

#[test]
fn the_artifacts_of_another_chat_never_show() -> TestResult {
    let mut model = Model::default();
    model.follow(Some(&chat(1)));
    assert!(!model.hear(News::Saved(chat(2), info(1, 1)?)));
    assert_eq!(model.edition(), None);
    model.hear(News::Saved(chat(1), info(1, 1)?));
    model.follow(Some(&chat(2)));
    assert_eq!(model.edition(), None);
    Ok(())
}

#[test]
fn a_late_listing_does_not_undo_a_newer_version() -> TestResult {
    let mut model = Model::default();
    model.follow(Some(&chat(1)));
    model.hear(News::Saved(chat(1), info(1, 3)?));
    model.learn(info(1, 2)?);
    assert_eq!(model.edition(), Some(edition(1, 3)));
    Ok(())
}

#[test]
fn the_panel_switches_artifacts_and_versions() -> TestResult {
    let mut rt = scene();
    assert!(rt.find(PAGE).is_some());
    assert!(rt.find(EARLIER).is_none());
    press(&mut rt, &chip_key(&info(1, 3)?));
    assert_eq!(rt.state.home.artifacts.edition(), Some(edition(1, 3)));
    press(&mut rt, EARLIER);
    assert_eq!(rt.state.home.artifacts.edition(), Some(edition(1, 2)));
    press(&mut rt, LATER);
    press(&mut rt, LATER);
    assert_eq!(rt.state.home.artifacts.edition(), Some(edition(1, 3)));
    Ok(())
}

#[test]
fn a_card_of_the_chat_opens_its_artifact() {
    let mut rt = scene();
    rt.update(|s, _| s.home.detail.hide_side());
    rt.frame(0.);
    assert!(rt.find(PAGE).is_none());
    let id = ToolUseId::from("Sales dashboard");
    press(&mut rt, &card_key(1, &id, ArtifactId(1)));
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find(PAGE).is_some());
    assert_eq!(rt.state.home.artifacts.edition(), Some(edition(1, 3)));
}

#[test]
fn opening_an_artifact_switches_away_from_an_extension() {
    let mut rt = scene();
    rt.update(|s, tx| {
        s.home.detail.show_extension();
        assert!(!s.home.detail.artifacts_open());
        s.home.open_artifact(ArtifactId(1), tx);
        assert!(s.home.detail.artifacts_open());
    });
}

#[test]
fn subagent_tool_output_cannot_open_a_main_chat_artifact() {
    let mut state = State::default();
    crate::scenes::snapshots::artifacts(&mut state);
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let messages = s
                .home
                .bridge
                .context_chat()
                .and_then(|chat| chat.tail.messages.last())
                .map_or(&[][..], std::slice::from_ref);
            crate::features::chat::view(s.home.subagent_chat(), messages, false, None, &[])
        },
        crate::WINDOW,
        Env::new(true, 1.),
    );
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("chat-tool-0-0").is_some());
    let id = ToolUseId::from("Sales dashboard");
    assert!(rt.find(&card_key(0, &id, ArtifactId(1))).is_none());
}

#[test]
fn a_problem_offers_to_try_again() {
    let mut rt = scene();
    rt.update(|s, _| {
        s.home.artifacts.reading = crate::ui::Load::Failed("The runtime stopped".into());
    });
    rt.frame(0.);
    assert!(rt.find(PAGE).is_none());
    press(&mut rt, RETRY);
    assert!(rt.find(PAGE).is_some());
}

#[test]
#[ignore = "needs a built engine named by KRAD_ARTIFACT_ENGINE"]
fn a_click_and_an_accent_reach_the_field_of_the_page() -> TestResult {
    const FIELD: &str = "<style>*{margin:0;border:0}input{width:100vw;height:100vh}</style><input>";
    let mut rt = scene();
    let files = ArtifactFileMap::from([(ARTIFACT_ENTRY.parse()?, FIELD.to_owned())]);
    let content = ArtifactContent {
        info: info(2, 1)?,
        version: ArtifactVersion::FIRST,
        files: files.try_into()?,
    };
    rt.update(|s, _| s.home.artifacts.painter.show(content));
    until(&mut rt, Painter::is_painted)?;
    press(&mut rt, PAGE);
    until(&mut rt, |painter| painter.caret().is_some())?;
    let before = rt.state.home.artifacts.painter.caret();
    rt.update(|s, tx| {
        let accent = Ime::Preedit("´".into(), None, Vec::new());
        assert!(compose(s, &accent, tx));
    });
    until(&mut rt, |painter| painter.caret() != before)?;
    Ok(())
}

fn until(rt: &mut Runtime<State>, done: impl Fn(&Painter) -> bool) -> TestResult {
    const WAIT: Duration = Duration::from_secs(30);
    const STEP: Duration = Duration::from_millis(10);
    let limit = Instant::now() + WAIT;
    while !done(&rt.state.home.artifacts.painter) {
        if let Some(problem) = rt.state.home.artifacts.painter.problem() {
            return Err(problem.into());
        }
        if Instant::now() > limit {
            return Err("the page did not answer in time".into());
        }
        rt.update(|s, tx| {
            crate::poll(s, 0., tx);
        });
        rt.frame(crate::test_support::FRAME);
        std::thread::sleep(STEP);
    }
    Ok(())
}

#[test]
fn a_saved_notice_only_makes_a_card_for_a_writing_tool() -> TestResult {
    use krad_domain::{SavedArtifact, ShownOutput, ToolCall, ToolKind};
    let output = ShownOutput {
        text: SavedArtifact(info(1, 1)?).to_string(),
        failure: None,
    };
    for (name, summary, accepted) in [
        ("create_artifact", "krad_code", true),
        ("mcp__krad_code__update_artifact", "", true),
        ("krad_code · create_artifact", "", true),
        ("update_artifact (krad_code MCP Server)", "", true),
        ("create_artifact", "other", false),
        ("mcp__other__create_artifact", "", false),
        ("mcp__krad_code__read_artifact", "", false),
        ("unrelated", "", false),
    ] {
        let call = ToolCall {
            id: None,
            name: name.into(),
            kind: ToolKind::Other,
            summary: summary.into(),
            edits: Vec::new(),
        };
        assert_eq!(
            super::saved(&call, Some(&output)).is_some(),
            accepted,
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn a_shell_command_that_saves_an_artifact_makes_its_card() -> TestResult {
    use krad_domain::{SavedArtifact, ShownOutput, ToolCall, ToolKind};
    let output = ShownOutput {
        text: format!("wrote index.html\n{}\n", SavedArtifact(info(1, 2)?)),
        failure: None,
    };
    for (command, accepted) in [
        ("krad-ade-agents artifact create \"Sales\" /tmp/sales", true),
        ("mkdir x && /opt/bin/krad artifact update 1 x", true),
        ("krad-ade-agents.exe artifact update 1 x", true),
        ("krad-ade-agents artifact read 1", false),
        ("echo artifact create", false),
        ("cat notes", false),
    ] {
        let call = ToolCall {
            id: None,
            name: "Bash".into(),
            kind: ToolKind::Shell,
            summary: command.into(),
            edits: Vec::new(),
        };
        let shown = super::saved(&call, Some(&output));
        assert_eq!(shown, accepted.then_some(info(1, 2)?), "{command}");
    }
    Ok(())
}

#[test]
fn switching_pages_discards_the_previous_read_immediately() -> TestResult {
    let mut rt = scene();
    let (send, receive) = std::sync::mpsc::channel();
    rt.state.home.artifacts.reading = crate::ui::Load::Pending(receive);
    press(&mut rt, &chip_key(&info(1, 3)?));
    assert!(send.send(Err("late error".into())).is_err());
    rt.state.home.artifacts.reading = crate::ui::Load::Failed("old version".into());
    press(&mut rt, EARLIER);
    assert!(rt.state.home.artifacts.problem().is_none());
    Ok(())
}
