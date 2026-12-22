use crate::features::review::{
    tests::{project_path, sample_detail, sample_mr, sample_user},
    Action, Model, Target,
};
use krad_domain::{
    review::{DiscussionId, JobId, MergeRequestIid, MergeRequestQuery},
    AgentPreset, CodeHost, EnvironmentName,
};
use krad_protocol::{
    CodeHostCommand, CodeHostLogin, Command, Fetched, ListedRequests, LoginNews, LoginState,
    RequestId, RequestRef, ReviewAct, ReviewAnswer, ReviewAnswered, ReviewCommand,
    ReviewConnection, ReviewWrite, SignInWith,
};
use std::{path::PathBuf, time::Duration};

const CODE_EXPIRY: Duration = Duration::from_mins(15);

fn target(root: &str) -> Target {
    Target {
        environment: EnvironmentName::new("main".to_owned()),
        root: PathBuf::from(root),
        harness: AgentPreset::ClaudeCode,
    }
}

fn review(target: &Target, act: ReviewAct) -> Command {
    Command::Review(ReviewCommand {
        environment: target.environment.clone(),
        root: target.root.clone(),
        act,
    })
}

fn answered(target: &Target, answer: ReviewAnswer) -> ReviewAnswered {
    ReviewAnswered {
        request: RequestId(1),
        environment: target.environment.clone(),
        root: target.root.clone(),
        answer,
    }
}

fn request(iid: u64) -> RequestRef {
    RequestRef {
        project: project_path(),
        iid: MergeRequestIid(iid),
    }
}

fn listed(model: &mut Model, place: &Target) {
    model.apply_answered(answered(
        place,
        ReviewAnswer::Listed {
            listed: Fetched::Ready(ListedRequests {
                project: project_path(),
                requests: vec![sample_mr(412, "Split runtime"), sample_mr(409, "ACP v2")],
            }),
        },
    ));
    while model.take_command().is_some() {}
}

#[test]
fn opening_probes_and_connects_once_per_place() {
    let mut model = Model::default();
    let place = target("/code/app");
    assert_eq!(model.take_command(), None);

    model.open(place.clone());
    assert_eq!(model.take_command(), Some(review(&place, ReviewAct::Probe)));
    assert_eq!(
        model.take_command(),
        Some(review(&place, ReviewAct::Connect))
    );
    assert_eq!(model.take_command(), None);

    model.open(Target {
        harness: AgentPreset::Codex,
        ..place.clone()
    });
    assert_eq!(model.take_command(), None);
    assert_eq!(
        model.target.as_ref().map(|t| t.harness),
        Some(AgentPreset::Codex)
    );

    model.selected_iid = Some(MergeRequestIid(7));
    let other = target("/code/other");
    model.open(other.clone());
    assert_eq!(model.selected_iid, None);
    assert_eq!(model.take_command(), Some(review(&other, ReviewAct::Probe)));
}

#[test]
fn connecting_lists_then_loads_the_detail_and_row_facts() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    while model.take_command().is_some() {}

    assert!(model.apply_answered(answered(
        &place,
        ReviewAnswer::Connected {
            connection: ReviewConnection::Ready {
                host: CodeHost::Github,
                me: sample_user(1, "jordi", "Jordi"),
            },
        },
    )));
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::List {
                query: MergeRequestQuery::default(),
            },
        ))
    );

    model.apply_answered(answered(
        &place,
        ReviewAnswer::Listed {
            listed: Fetched::Ready(ListedRequests {
                project: project_path(),
                requests: vec![sample_mr(412, "Split runtime")],
            }),
        },
    ));
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::Detail {
                request: request(412),
            },
        ))
    );
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::Facts {
                project: project_path(),
                iids: vec![MergeRequestIid(412)],
            },
        ))
    );
}

#[test]
fn answers_for_another_place_are_ignored() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place);
    let elsewhere = target("/code/other");
    assert!(!model.apply_answered(answered(
        &elsewhere,
        ReviewAnswer::Probed {
            host: Some(CodeHost::Gitlab),
        },
    )));
    assert_eq!(model.host, None);
}

#[test]
fn sign_in_and_fix_become_their_runtime_commands() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    while model.take_command().is_some() {}

    model.queue(Action::SignIn(SignInWith::GithubDevice));
    assert_eq!(
        model.take_command(),
        Some(Command::CodeHost(CodeHostCommand::SignIn {
            with: SignInWith::GithubDevice,
        }))
    );

    model.queue(Action::FixJob {
        request: request(412),
        job: JobId(77),
    });
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::FixJob {
                request: request(412),
                job: JobId(77),
                harness: AgentPreset::ClaudeCode,
            },
        ))
    );
}

#[test]
fn a_failed_write_undoes_only_its_own_optimistic_change() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);

    model.approved_local = Some(true);
    model.resolved_local.insert("disc-1".to_owned());
    model.resolved_local.insert("disc-2".to_owned());
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Resolve {
            discussion: DiscussionId("disc-1".to_owned()),
        },
    });
    assert!(model.take_command().is_some());
    model.apply_refused("Runtime unavailable".to_owned());
    assert_eq!(model.error.as_deref(), Some("Runtime unavailable"));
    assert!(model.busy.is_none());
    assert!(!model.resolved_local.contains("disc-1"));
    assert!(model.resolved_local.contains("disc-2"));
    assert_eq!(model.approved_local, Some(true));

    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Approve,
    });
    assert!(model.take_command().is_some());
    model.apply_answered(answered(
        &place,
        ReviewAnswer::Written {
            failure: Some("Forbidden".to_owned()),
        },
    ));
    assert_eq!(model.approved_local, None);
    assert!(model.resolved_local.contains("disc-2"));
}

#[test]
fn a_merge_refreshes_the_list_and_a_comment_reloads_the_detail() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);

    model.draft.comment.replace_text("Ship it");
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Comment {
            body: "Ship it".to_owned(),
        },
    });
    assert!(model.take_command().is_some());
    model.apply_answered(answered(&place, ReviewAnswer::Written { failure: None }));
    assert_eq!(model.draft.comment.text, "");
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::Detail {
                request: request(412),
            },
        ))
    );

    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Merge {
            options: krad_domain::review::MergeOptions::default(),
        },
    });
    assert!(model.take_command().is_some());
    model.apply_answered(answered(&place, ReviewAnswer::Written { failure: None }));
    assert_eq!(model.notice.as_deref(), Some("Merged."));
    assert_eq!(
        model.take_command(),
        Some(review(
            &place,
            ReviewAct::List {
                query: MergeRequestQuery::default(),
            },
        ))
    );
}

#[test]
fn a_late_detail_does_not_steal_the_selection() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);

    model.select_remote(MergeRequestIid(409));
    model.apply_answered(answered(
        &place,
        ReviewAnswer::Detail {
            detail: sample_detail(sample_mr(412, "Split runtime, renamed")),
        },
    ));
    assert_eq!(model.selected_iid, Some(MergeRequestIid(409)));
    assert!(model.detail.is_none());
    assert!(model.busy.is_some());
    assert!(model
        .requests
        .iter()
        .any(|mr| mr.title == "Split runtime, renamed"));
}

#[test]
fn code_host_logins_prompt_and_reconnect() {
    let mut model = Model::default();
    let place = target("/code/app");
    let waiting = CodeHostLogin {
        host: CodeHost::Github,
        state: LoginState::WaitingForCode {
            user_code: "ABCD-1234".to_owned(),
            page: "https://github.com/login/device".to_owned(),
            expires_in: CODE_EXPIRY,
        },
        news: None,
    };
    assert!(!model.apply_login(&waiting));

    model.open(place.clone());
    while model.take_command().is_some() {}
    assert!(model.apply_login(&waiting));
    assert!(model
        .notice
        .as_deref()
        .is_some_and(|notice| notice.contains("ABCD-1234")));

    assert!(model.apply_login(&CodeHostLogin {
        host: CodeHost::Github,
        state: LoginState::SignedOut,
        news: Some(LoginNews::SignedIn {
            username: "jordi".to_owned(),
        }),
    }));
    assert_eq!(
        model.take_command(),
        Some(review(&place, ReviewAct::Connect))
    );
}

#[path = "review_drafts.rs"]
mod drafts;
