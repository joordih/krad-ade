use super::*;
use krad_domain::{EnvironmentName, SessionId, TerminalId};
use krad_protocol::AgentRef;
use std::path::PathBuf;

fn sample_target() -> start::Target {
    start::Target {
        host: krad_domain::Host::Local,
        key: AgentRef {
            environment: EnvironmentName::new("local".into()),
            terminal: TerminalId(1),
        },
        session: SessionId(1),
        root: PathBuf::from("/tmp"),
    }
}

#[test]
fn color_line_matches_terminal_palette() {
    let prompt = "~/krad-ade git:(runtime-split) > cargo test";
    let spans = color_line(prompt);
    assert_eq!(spans.len(), 5);
    assert_eq!(spans[0].color, Some(ink(CYAN)));
    assert_eq!(spans[1].color, Some(ink(DIM)));
    assert_eq!(spans[2].color, Some(ink(CYAN)));
    assert_eq!(spans[3].color, Some(ink(DIM)));
    assert_eq!(spans[4].color, Some(ink(GREEN)));

    let compiling = "   Compiling krad-runtime v0.6.0";
    let comp_spans = color_line(compiling);
    assert_eq!(comp_spans.len(), 1);
    assert_eq!(comp_spans[0].color, Some(ink(GREEN)));

    let err_spans = color_line("error[E0308]: mismatched types");
    assert_eq!(err_spans[0].color, Some(ink(RED)));

    let warn_spans = color_line("warning: unused variable");
    assert_eq!(warn_spans[0].color, Some(ink(YELLOW)));

    assert_eq!(color_line("running 6 tests"), Vec::new());
}

#[test]
fn starts_only_once_until_running() -> Result<(), &'static str> {
    let mut model = Model::default();
    let query = model
        .sync_target(Some(sample_target()))
        .ok_or("missing query")?;
    assert!(model.sync_target(Some(sample_target())).is_none());
    model.apply(Update::Idle);
    model.start_shell();
    model.start_shell();
    assert!(matches!(query.input.try_recv(), Ok(Action::Start)));
    model.apply(Update::Running);
    model.start_shell();
    assert!(query.input.try_recv().is_err());
    Ok(())
}

#[test]
fn a_failed_terminal_attachment_wakes_the_window_once() -> Result<(), Box<dyn std::error::Error>> {
    let mut model = Model::default();
    let mut query = model
        .sync_target(Some(sample_target()))
        .ok_or("missing target")?;
    let (wake, receive) = std::sync::mpsc::channel();
    query.wake = Some(Arc::new(move || {
        let _ = wake.send(());
    }));
    let runtime = krad_runtime::Runtime::start(krad_runtime::RuntimeSetup::default())?;
    let client = krad_client::InProcess::new(runtime);
    assert!(start::start(&client, query).is_none());
    receive.try_recv()?;
    assert!(model.poll(&mut Tx::default()));
    assert!(matches!(model.status, Status::Error(_)));
    assert!(!model.poll(&mut Tx::default()));
    assert!(receive.try_recv().is_err());
    Ok(())
}
