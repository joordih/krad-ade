#[path = "support/feed.rs"]
mod feed;

use feed::TestFeed;
use futures::executor::block_on;
use krad_agents::{call, Caller, PromptRequest, Request, Response, TerminalHandle};
use krad_domain::{
    EnvironmentData, EnvironmentName, PromptEnding, PromptForm, PromptItem, PromptOutcome,
    PromptReply, RuntimeState, WhenNobody,
};
use krad_protocol::{Command, ErrorCode, EventKind, PromptCommand, Reply};
use krad_runtime::{BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup};
use std::error::Error;
use std::thread;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const WAIT: Duration = Duration::from_secs(10);

fn start() -> Result<(RuntimeHandle, TestFeed), Box<dyn Error>> {
    let data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let runtime = Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![data],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let (feed, _) = TestFeed::follow(&runtime)?;
    Ok((runtime, feed))
}

fn asked(when_nobody: WhenNobody) -> Request {
    Request::Prompt(PromptRequest {
        title: "Deploy to staging?".to_owned(),
        detail: None,
        form: PromptForm::Choice {
            items: vec![
                PromptItem::new("yes", "Deploy"),
                PromptItem::new("no", "Not now"),
            ],
            allow_other: false,
        },
        timeout_secs: 60,
        when_nobody,
    })
}

fn ask_from_agent(
    runtime: &RuntimeHandle,
    request: Request,
) -> Result<thread::JoinHandle<Result<Response, krad_agents::AgentsError>>, Box<dyn Error>> {
    let endpoint = &runtime.bus().ok_or("no bus")?.endpoint;
    let address = endpoint.address.to_string();
    let token = endpoint.token.clone();
    let caller = Caller::Terminal(TerminalHandle {
        environment: ENVIRONMENT.to_owned(),
        terminal: 4,
    });
    Ok(thread::spawn(move || {
        call(&address, &token, &caller, request)
    }))
}

fn raised(feed: &TestFeed) -> Result<krad_protocol::PendingPrompt, Box<dyn Error>> {
    feed.until(WAIT, None, |kind| match kind {
        EventKind::PromptRaised(pending) => Some(*pending),
        _ => None,
    })?
    .ok_or_else(|| "no prompt was raised".into())
}

fn send(runtime: &RuntimeHandle, command: PromptCommand) -> Result<Reply, Box<dyn Error>> {
    Ok(block_on(
        runtime.send(runtime.next_request(), Command::Prompt(command)),
    )?)
}

#[test]
fn an_agent_s_question_is_answered_once_by_the_first_client() -> TestResult {
    let (runtime, feed) = start()?;
    let asking = ask_from_agent(&runtime, asked(WhenNobody::Wait))?;
    let pending = raised(&feed)?;
    let yes = PromptReply::Chosen {
        id: "yes".to_owned(),
    };
    let answer = PromptCommand::Answer {
        prompt: pending.prompt,
        reply: yes.clone(),
    };
    assert_eq!(send(&runtime, answer.clone())?, Reply::Accepted);
    assert!(matches!(
        send(&runtime, answer)?,
        Reply::Refused {
            code: ErrorCode::AlreadyAnswered,
            ..
        }
    ));
    let answered = asking.join().map_err(|_| "the agent panicked")??;
    assert_eq!(
        answered,
        Response::Prompted(PromptOutcome::Answered { reply: yes })
    );
    Ok(())
}

#[test]
fn a_cancelled_question_tells_the_agent_so() -> TestResult {
    let (runtime, feed) = start()?;
    let asking = ask_from_agent(&runtime, asked(WhenNobody::Fail))?;
    let pending = raised(&feed)?;
    assert_eq!(
        send(
            &runtime,
            PromptCommand::Cancel {
                prompt: pending.prompt
            }
        )?,
        Reply::Accepted
    );
    let answered = asking.join().map_err(|_| "the agent panicked")??;
    assert_eq!(
        answered,
        Response::Prompted(PromptOutcome::Ended {
            ending: PromptEnding::Cancelled
        })
    );
    Ok(())
}

fn declare(runtime: &RuntimeHandle) -> TestResult {
    let declared = Command::Client(krad_protocol::ClientCommand::Declare {
        commands: vec![krad_domain::AppCommandInfo {
            id: "view.toggle_sidebar".to_owned(),
            title: "Toggle sidebar".to_owned(),
        }],
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), declared))?,
        Reply::Accepted
    );
    Ok(())
}

#[test]
fn an_app_command_from_the_bus_runs_in_the_window_that_performs_it() -> TestResult {
    let (runtime, feed) = start()?;
    declare(&runtime)?;
    let listed = ask_from_agent(&runtime, Request::AppCommands)?
        .join()
        .map_err(|_| "the agent panicked")??;
    let Response::AppCommands(commands) = listed else {
        return Err(format!("not app commands: {listed:?}").into());
    };
    assert_eq!(commands.len(), 1);
    let unknown = ask_from_agent(
        &runtime,
        Request::Do {
            command: "view.teleport".to_owned(),
            origin: krad_domain::CommandOrigin::Cli,
        },
    )?
    .join()
    .map_err(|_| "the agent panicked")??;
    assert!(
        matches!(unknown, Response::Error(error) if error.code == krad_agents::ErrorCode::NotFound)
    );
    let asking = ask_from_agent(
        &runtime,
        Request::Do {
            command: "view.toggle_sidebar".to_owned(),
            origin: krad_domain::CommandOrigin::Cli,
        },
    )?;
    let requested = feed
        .until(WAIT, None, |kind| match kind {
            EventKind::PerformRequested(requested) => Some(requested),
            _ => None,
        })?
        .ok_or("no window was asked")?;
    assert_eq!(requested.origin, krad_domain::CommandOrigin::Cli);
    let performed = Command::Client(krad_protocol::ClientCommand::Performed {
        call: requested.call,
        outcome: krad_domain::PerformOutcome::Done,
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), performed))?,
        Reply::Accepted
    );
    let answered = asking.join().map_err(|_| "the agent panicked")??;
    assert_eq!(
        answered,
        Response::Performed {
            command: "view.toggle_sidebar".to_owned()
        }
    );
    Ok(())
}
