use krad_domain::{
    AgentPreset, AgentState, DirEntry, EnvironmentName, HarnessHealth, Host, HostPlatform,
    ModelOffer, PlanUsage, ResumeId, UsageFailure,
};
use krad_host::HostError;
use krad_protocol::{AgentRef, Answer, HealthPlace, RequestId};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::thread;

use crate::chats::{
    AcpSecretsRead, ChatCheckpoint, ChatEarlier, ChatOpening, FilesIndexed, McpLaunched, McpRead,
};
use crate::cloud::runners::RunnerDone;
use crate::cloud::runs::LivenessChecked;
use crate::cloud::CloudDone;
use crate::harnesses::adapters::AdapterDone;
use crate::harnesses::gateway::{GatewayForgotten, GatewayRead};
use crate::harnesses::models::AcpOffersRead;
use crate::harnesses::opencode::{CloudOpencodeStarted, OpencodeListed, OpencodeStarted};
use crate::harnesses::usage::UsageKey;
use crate::hosts::{AgentsFound, Attempt, LocalFound, RemoteBus};
use crate::input::Input;
use crate::repo::code_hosts::Observed;
use crate::repo::git::GitJob;
use crate::repo::reviews::ReviewDone;
use crate::runtime::{
    AcpAuthDone, AnswerSink, ArtifactSaved, AttachedLine, ChatImageDone, LinesCounted,
    SignInEnvRead,
};
use crate::variants::VariantJob;

const JOB_THREAD: &str = "krad-runtime-job";

#[derive(Debug)]
pub(crate) enum JobDone {
    FolderListed {
        folder: (EnvironmentName, PathBuf),
        listed: Result<Vec<DirEntry>, String>,
    },
    Answered {
        answer: Box<Answer>,
        sink: AnswerSink,
    },
    AcpSessionDeleted {
        environment: EnvironmentName,
        agent: krad_domain::AcpAgentId,
        session: ResumeId,
        answer: Box<Answer>,
        sink: AnswerSink,
    },
    Uploaded {
        request: RequestId,
        answer: Box<Answer>,
        sink: AnswerSink,
    },
    HarnessChecked {
        place: HealthPlace,
        harness: AgentPreset,
        health: HarnessHealth,
    },
    ModelsListed {
        key: (Host, AgentPreset),
        listed: Result<Vec<ModelOffer>, String>,
    },
    UsageRead {
        key: UsageKey,
        read: Result<PlanUsage, UsageFailure>,
    },
    HostConnected {
        environment: EnvironmentName,
        host: Host,
        attempt: Attempt,
        outcome: Result<HostPlatform, HostError>,
    },
    RemoteBusPrepared {
        environment: EnvironmentName,
        host: Host,
        prepared: Result<RemoteBus, String>,
    },
    ChatOpened(ChatOpening),
    ChatEarlier(ChatEarlier),
    ChatCheckpoint(ChatCheckpoint),
    ChatImage(ChatImageDone),
    Artifact(ArtifactSaved),
    FilesIndexed(FilesIndexed),
    GatewayChecked(GatewayRead),
    GatewayForgotten(GatewayForgotten),
    OpencodeStarted(OpencodeStarted),
    OpencodeListed(OpencodeListed),
    AcpSecretsRead(AcpSecretsRead),
    AcpOffersRead(AcpOffersRead),
    AcpAuthDone(AcpAuthDone),
    AttachedLine(AttachedLine),
    OpencodeTerminal {
        terminal: AgentRef,
        state: AgentState,
    },
    AntigravitySnapshot {
        terminal: AgentRef,
        present: Option<Vec<ResumeId>>,
    },
    AntigravityFound {
        terminal: AgentRef,
        resume: Option<ResumeId>,
    },
    AntigravityTurn {
        terminal: AgentRef,
        state: Option<AgentState>,
    },
    SignInEnvRead(SignInEnvRead),
    HostAgentsFound(AgentsFound),
    LocalAgentsFound(LocalFound),
    McpRead(McpRead),
    McpLaunched(McpLaunched),
    Git(GitJob),
    KraddieLines(LinesCounted),
    Adapter(AdapterDone),
    Variant(VariantJob),
    CodeHosts(Vec<Observed>),
    Review(Box<ReviewDone>),
    Runner(Box<RunnerDone>),
    Cloud(Box<CloudDone>),
    CloudLiveness(LivenessChecked),
    CloudOpencodeStarted(CloudOpencodeStarted),
}

#[derive(Clone, Debug)]
pub(crate) struct Jobs(SyncSender<Input>);

impl Jobs {
    pub(crate) const fn new(inbox: SyncSender<Input>) -> Self {
        Self(inbox)
    }

    pub(crate) fn run(&self, work: impl FnOnce() -> JobDone + Send + 'static) -> io::Result<()> {
        self.run_reporting(move |steps| steps.report(work()))
    }

    pub(crate) fn steps(&self) -> Steps {
        Steps(self.0.clone())
    }

    pub(crate) fn run_reporting(
        &self,
        work: impl FnOnce(&Steps) + Send + 'static,
    ) -> io::Result<()> {
        let steps = Steps(self.0.clone());
        thread::Builder::new()
            .name(JOB_THREAD.to_owned())
            .spawn(move || work(&steps))
            .map(drop)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Steps(SyncSender<Input>);

impl Steps {
    pub(crate) fn report(&self, done: JobDone) {
        if self.0.send(Input::JobDone(done)).is_err() {
            tracing::trace!("a job reported after the runtime stopped");
        }
    }
}
