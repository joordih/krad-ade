use krad_domain::IntegrationReport;
use krad_host::{HostCommand, HostLink};
use krad_protocol::{Answer, ErrorCode, IntegrationCommand, Reply};
use std::path::Path;

use super::{refused, AnswerSink, Runtime, UNSUPPORTED_COMMAND};
use crate::environments::UNKNOWN_ENVIRONMENT;

const INTEGRATION_VERB: &str = "integration";
const FLAG_JSON: &str = "--json";
const FLAG_AGENT: &str = "--agent";
const NO_CLI: &str = "the environment's host has no krad CLI yet; connect it first";

fn failed(message: impl Into<String>) -> Answer {
    Answer::Failed {
        code: ErrorCode::Failed,
        message: message.into(),
    }
}

fn run(link: &HostLink, cli: &Path, args: Vec<String>) -> Answer {
    let mut command = HostCommand::new(cli);
    command.args(args);
    let output = match link.output(&command) {
        Ok(output) => output,
        Err(error) => return failed(error.to_string()),
    };
    match serde_json::from_slice::<IntegrationReport>(&output.stdout) {
        Ok(report) => Answer::Integration {
            report: Box::new(report),
        },
        Err(_) => failed(String::from_utf8_lossy(&output.stderr).trim().to_owned()),
    }
}

impl Runtime {
    pub(super) fn execute_integration(
        &self,
        command: IntegrationCommand,
        sink: AnswerSink,
    ) -> Reply {
        let IntegrationCommand::Run {
            environment,
            task,
            agents,
        } = command
        else {
            return refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND);
        };
        let Some(host) = self.environments.host_of(&environment) else {
            return refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        };
        let link = self.hosts.link(&host);
        let Some(cli) = self.hosts.cli_on(&link) else {
            return refused(ErrorCode::Unavailable, NO_CLI);
        };
        let mut args = vec![
            INTEGRATION_VERB.to_owned(),
            task.name().to_owned(),
            FLAG_JSON.to_owned(),
        ];
        for agent in agents {
            args.push(FLAG_AGENT.to_owned());
            args.push(agent.name().to_owned());
        }
        self.answer_in_job(sink, move || run(&link, &cli, args))
    }
}
