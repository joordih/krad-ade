use super::{
    format::{change_delta, format_duration, parse_diff_lines, DiffLineKind},
    view, Action, Tab,
};
use crate::{
    runtime::profile::{Group, Review},
    test_support::press,
    State,
};
use krad_domain::{
    review::{
        Approvals, Change, CiStatus, Commit, CommitSha, Discussion, DiscussionId, HeadRepository,
        Job, JobId, MergeOptions, MergeRequest, MergeRequestIid, MergeRequestState, Note, NoteId,
        NotePosition, Pipeline, PipelineId, ProjectPath, User, UserId,
    },
    AnchorState, CodeHost, DiffAnchor, DiffComment, DiffCommentId, DiffQuote, DiffSide,
    GitlabSignIn, HunkFingerprint, HunkLines, LineSpan,
};
use krad_protocol::{
    Fetched, FixOutcome, ListedRequests, RequestDetailRead, RequestRef, ReviewAnswer,
    ReviewConnection, ReviewWrite, RowFacts, SignInWith,
};
use rune::{Env, Runtime};

pub(super) fn sample_user(id: u64, username: &str, name: &str) -> User {
    User {
        id: UserId(id),
        username: username.to_owned(),
        name: name.to_owned(),
    }
}

pub(super) fn sample_mr(iid: u64, title: &str) -> MergeRequest {
    MergeRequest {
        iid: MergeRequestIid(iid),
        title: title.to_owned(),
        description: Some("Moves state into `krad-runtime` cleanly.".to_owned()),
        state: MergeRequestState::Opened,
        draft: false,
        author: sample_user(1, "jordi", "Jordi"),
        reviewers: Vec::new(),
        source_branch: "runtime-split".to_owned(),
        head_repository: HeadRepository::Same,
        target_branch: "main".to_owned(),
        sha: Some(CommitSha("3f2c1a9deadbeef".to_owned())),
        detailed_merge_status: None,
        has_conflicts: false,
        user_notes_count: 1,
        web_url: "https://gitlab.example/krad/krad-ade/-/merge_requests/412".to_owned(),
        created_at: "2026-12-19T18:00:00Z".to_owned(),
        updated_at: "2026-12-19T19:00:00Z".to_owned(),
        head_pipeline: Some(Pipeline {
            id: PipelineId(9),
            sha: CommitSha("3f2c1a9deadbeef".to_owned()),
            git_ref: "runtime-split".to_owned(),
            status: CiStatus::Success,
            web_url: String::new(),
            created_at: None,
            duration: Some(90),
        }),
        diff_refs: None,
    }
}

pub(super) fn sample_detail(mr: MergeRequest) -> Box<RequestDetailRead> {
    Box::new(RequestDetailRead {
        iid: mr.iid,
        request: Fetched::Ready(mr),
        jobs: Fetched::Ready(vec![
            Job {
                id: JobId(76),
                name: "fmt".to_owned(),
                stage: "Check".to_owned(),
                status: CiStatus::Success,
                web_url: String::new(),
                duration: Some(8.0),
            },
            Job {
                id: JobId(77),
                name: "clippy".to_owned(),
                stage: "Check".to_owned(),
                status: CiStatus::Failed,
                web_url: String::new(),
                duration: Some(72.0),
            },
            Job {
                id: JobId(78),
                name: "macos-arm64".to_owned(),
                stage: "Package".to_owned(),
                status: CiStatus::Running,
                web_url: String::new(),
                duration: None,
            },
        ]),
        commits: Fetched::Ready(vec![Commit {
            id: CommitSha("3f2c1a9deadbeef".to_owned()),
            short_id: "3f2c1a9".to_owned(),
            title: "Move session state to runtime".to_owned(),
            message: "Move session state to runtime".to_owned(),
            author_name: "Jordi".to_owned(),
            authored_date: Some("2026-12-19T18:30:00Z".to_owned()),
            web_url: None,
        }]),
        changes: Fetched::Ready(vec![
            Change {
                old_path: "src/client.rs".to_owned(),
                new_path: "src/client.rs".to_owned(),
                diff: "@@ -30,3 +30,4 @@\n impl Client {\n-    poll();\n+    follow();\n+    apply();\n }".to_owned(),
                new_file: false,
                renamed_file: false,
                deleted_file: false,
            },
            Change {
                old_path: "src/events.rs".to_owned(),
                new_path: "src/events.rs".to_owned(),
                diff: "@@ -0,0 +1,2 @@\n+pub struct Event;\n+pub struct Seq;".to_owned(),
                new_file: true,
                renamed_file: false,
                deleted_file: false,
            },
        ]),
        discussions: Fetched::Ready(vec![Discussion {
            id: DiscussionId("disc-1".to_owned()),
            individual_note: false,
            notes: vec![
                Note {
                    id: NoteId(10),
                    body: "Drop to snapshot when behind.".to_owned(),
                    author: sample_user(2, "iris", "Iris"),
                    created_at: "2026-12-19T18:45:00Z".to_owned(),
                    system: false,
                    resolvable: true,
                    resolved: false,
                    position: Some(NotePosition {
                        old_path: Some("src/client.rs".to_owned()),
                        new_path: Some("src/client.rs".to_owned()),
                        old_line: None,
                        new_line: Some(31),
                    }),
                },
                Note {
                    id: NoteId(11),
                    body: "Agreed, adding threshold.".to_owned(),
                    author: sample_user(1, "jordi", "Jordi"),
                    created_at: "2026-12-19T18:50:00Z".to_owned(),
                    system: false,
                    resolvable: false,
                    resolved: false,
                    position: None,
                },
            ],
        }]),
        approvals: Fetched::Ready(Approvals {
            approved: false,
            approvals_required: 2,
            approvals_left: 1,
            approved_by: Vec::new(),
        }),
        pipelines: Fetched::Ready(Vec::new()),
    })
}

pub(super) fn project_path() -> ProjectPath {
    "krad/krad-ade".parse().unwrap_or_else(|_| unreachable!())
}

#[test]
fn saved_reviews_switch_files_and_clear_hidden_comments_on_selection() {
    let mut rt = Runtime::new(
        State::default(),
        |state, cx| {
            let comments = ["a.rs", "b.rs"]
                .into_iter()
                .zip(0_u64..)
                .map(|(name, id)| DiffComment {
                    id: DiffCommentId(id),
                    quote: DiffQuote {
                        anchor: DiffAnchor {
                            path: name.into(),
                            hunk: HunkFingerprint::new([name.as_bytes()]),
                            lines: HunkLines::new(1, 1),
                        },
                        span: LineSpan {
                            side: DiffSide::New,
                            first: 1,
                            last: 1,
                        },
                        excerpt: vec!["let value = 2;".into()],
                    },
                    text: "Review a change".into(),
                    state: AnchorState::Current,
                })
                .collect();
            let group = Group {
                name: "krad-ade".into(),
                reviews: vec![
                    Review {
                        title: "First".into(),
                        comments,
                        ..Review::default()
                    },
                    Review {
                        title: "Second".into(),
                        ..Review::default()
                    },
                ],
                ..Group::default()
            };
            view(&state.home.review, &group, cx.window_size().0)
        },
        (1184., 848.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "Changes");
    press(&mut rt, "review-file-1");
    assert!(rt
        .presented("review-fold-1")
        .is_some_and(|(b, _)| b[0] + b[2] <= 1184.));
    assert!(rt.find("review-fold-0").is_none());
    press(&mut rt, "review-fold-1");
    press(&mut rt, "Pipeline");
    press(&mut rt, "Commits");
    press(&mut rt, "Overview");
    assert!(rt.state.home.review.local_folded.contains(&1));
    press(&mut rt, "review-session-1");
    assert_eq!(rt.state.home.review.local_selected, 1);
    assert!(rt.state.home.review.local_folded.is_empty());
    assert_eq!(rt.state.home.review.selected_file, 0);
}

#[test]
fn apply_answer_updates_connection_list_facts_detail_writes_and_fix() {
    let mut model = super::Model::default();
    let project = project_path();
    let mut mr1 = sample_mr(412, "Split runtime from UI");
    mr1.detailed_merge_status = Some(krad_domain::review::MergeStatus::Mergeable);
    mr1.author = sample_user(3, "alex", "Alex");
    let mr2 = sample_mr(409, "ACP v2 transport");

    model.apply_answer(ReviewAnswer::Probed {
        host: Some(CodeHost::Gitlab),
    });
    assert_eq!(model.host, Some(CodeHost::Gitlab));

    model.apply_answer(ReviewAnswer::Connected {
        connection: ReviewConnection::Ready {
            host: CodeHost::Gitlab,
            me: sample_user(1, "jordi", "Jordi"),
        },
    });
    assert!(matches!(
        model.connection,
        Some(ReviewConnection::Ready {
            host: CodeHost::Gitlab,
            ..
        })
    ));
    assert_eq!(model.take_action(), Some(Action::RefreshList));

    model.apply_answer(ReviewAnswer::Listed {
        listed: Fetched::Ready(ListedRequests {
            project: project.clone(),
            requests: vec![mr1.clone(), mr2],
        }),
    });
    assert_eq!(model.selected_iid, Some(MergeRequestIid(412)));
    assert_eq!(
        model.take_action(),
        Some(Action::LoadDetail(RequestRef {
            project: project.clone(),
            iid: MergeRequestIid(412),
        }))
    );
    assert_eq!(
        model.take_action(),
        Some(Action::Facts {
            project: project.clone(),
            iids: vec![MergeRequestIid(412), MergeRequestIid(409)],
        })
    );

    model.apply_answer(ReviewAnswer::Facts {
        iid: MergeRequestIid(412),
        facts: Fetched::Ready(RowFacts {
            pipeline: Some(CiStatus::Failed),
            approvals: Approvals {
                approved: true,
                approvals_required: 2,
                approvals_left: 1,
                approved_by: Vec::new(),
            },
        }),
    });
    assert!(model.facts.contains_key(&MergeRequestIid(412)));

    model.approved_local = Some(true);
    model.resolved_local.insert("disc-1".to_owned());
    model.apply_answer(ReviewAnswer::Detail {
        detail: sample_detail(mr1),
    });
    assert!(model.approved_local.is_none());
    assert!(model.resolved_local.is_empty());
}

#[test]
fn only_acknowledged_writes_change_the_active_draft_and_approval() {
    let project = project_path();
    let mut rt = remote_runtime(&project);
    let model = &mut rt.state.home.review;
    model.draft.comment.replace_text("Looks good");
    model.apply_answer(ReviewAnswer::Written { failure: None });
    assert_eq!(model.draft.comment.text, "Looks good");
    model.queue(Action::Write {
        request: RequestRef {
            project: project.clone(),
            iid: MergeRequestIid(412),
        },
        write: ReviewWrite::Comment {
            body: "Looks good".into(),
        },
    });
    assert!(matches!(model.take_action(), Some(Action::Write { .. })));
    model.apply_answer(ReviewAnswer::Written { failure: None });
    assert_eq!(model.draft.comment.text, "");
    assert_eq!(
        model.take_action(),
        Some(Action::LoadDetail(RequestRef {
            project,
            iid: MergeRequestIid(412),
        }))
    );

    model.approved_local = Some(true);
    model.queue(Action::Write {
        request: RequestRef {
            project: project_path(),
            iid: MergeRequestIid(412),
        },
        write: ReviewWrite::Approve,
    });
    assert!(matches!(model.take_action(), Some(Action::Write { .. })));
    model.apply_answer(ReviewAnswer::Written {
        failure: Some("permission denied".to_owned()),
    });
    assert_eq!(model.error.as_deref(), Some("permission denied"));
    assert!(model.approved_local.is_none());

    model.queue(Action::FixJob {
        request: RequestRef {
            project: project_path(),
            iid: MergeRequestIid(412),
        },
        job: JobId(77),
    });
    assert!(matches!(model.take_action(), Some(Action::FixJob { .. })));
    model.apply_answer(ReviewAnswer::Fixed {
        job: JobId(77),
        fix: FixOutcome::Started {
            branch: "runtime-split".to_owned(),
        },
    });
    assert!(model.error.is_none());
    assert!(model
        .notice
        .as_deref()
        .is_some_and(|msg| msg.contains("runtime-split")));
}

pub(super) fn remote_runtime(project: &ProjectPath) -> Runtime<State> {
    remote_at(project, 1200.)
}

pub(super) fn remote_at(project: &ProjectPath, width: f32) -> Runtime<State> {
    let mut mr1 = sample_mr(412, "Split runtime from UI");
    mr1.detailed_merge_status = Some(krad_domain::review::MergeStatus::Mergeable);
    mr1.author = sample_user(3, "alex", "Alex");
    let mr2 = sample_mr(409, "ACP v2 transport");
    let mut initial = State::default();
    initial.home.review.apply_answer(ReviewAnswer::Connected {
        connection: ReviewConnection::Ready {
            host: CodeHost::Gitlab,
            me: sample_user(1, "jordi", "Jordi"),
        },
    });
    initial.home.review.apply_answer(ReviewAnswer::Listed {
        listed: Fetched::Ready(ListedRequests {
            project: project.clone(),
            requests: vec![mr1.clone(), mr2],
        }),
    });
    while initial.home.review.take_action().is_some() {}
    initial.home.review.apply_answer(ReviewAnswer::Detail {
        detail: sample_detail(mr1),
    });
    let mut rt = Runtime::new(
        initial,
        |state, cx| view(&state.home.review, &Group::default(), cx.window_size().0),
        (width, 860.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn remote_review_formats_the_description_and_thread_without_rewriting_the_source() {
    let mut rt = remote_runtime(&project_path());
    let source = "## Summary\n- **Read** `café.rs`\n\n```rust\nlet key = \"**literal**\";\n```";
    rt.update(|s, _| {
        let mut mr = sample_mr(412, "Split runtime from UI");
        mr.description = Some(source.into());
        let mut detail = sample_detail(mr);
        if let Fetched::Ready(threads) = &mut detail.discussions {
            let reply = &mut threads[0].notes[1];
            reply.author.name = "**Author**".into();
            reply.body = "Try `poll()`".into();
        }
        s.home.review.apply_answer(ReviewAnswer::Detail { detail });
    });
    rt.frame(0.);
    let labels = rt.a11y_json();
    for text in [
        "Summary",
        "Read café.rs",
        "**literal**",
        "**Author**",
        "Try poll()",
    ] {
        assert!(labels.contains(text), "{text}");
    }
    assert!(!labels.contains("## Summary"));
    assert!(
        matches!(rt.state.home.review.active_detail().map(|d| &d.request),
        Some(Fetched::Ready(mr)) if mr.description.as_deref() == Some(source))
    );
}

#[test]
fn remote_review_overview_approve_resolve_and_comment() {
    let project = project_path();
    let mut rt = remote_runtime(&project);

    press(&mut rt, "live-review-approve");
    assert_eq!(rt.state.home.review.approved_local, None);
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::Write {
            request: RequestRef {
                project: project.clone(),
                iid: MergeRequestIid(412),
            },
            write: ReviewWrite::Approve,
        })
    );

    rt.update(|s, _| {
        let model = &mut s.home.review;
        model.apply_answer(ReviewAnswer::Written { failure: None });
        assert_eq!(model.approved_local, Some(true));
        assert!(matches!(model.take_action(), Some(Action::LoadDetail(_))));
        let mut detail = sample_detail(sample_mr(412, "Review"));
        if let Fetched::Ready(approvals) = &mut detail.approvals {
            approvals.approved_by.push(krad_domain::review::Approval {
                user: sample_user(1, "jordi", "Jordi"),
            });
        }
        model.apply_answer(ReviewAnswer::Detail { detail });
    });
    rt.frame(0.);
    press(&mut rt, "live-review-thread-toggle-0");
    assert!(rt.state.home.review.resolved_local.contains("disc-1"));
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::Write {
            request: RequestRef {
                project: project.clone(),
                iid: MergeRequestIid(412),
            },
            write: ReviewWrite::Resolve {
                discussion: DiscussionId("disc-1".to_owned()),
            },
        })
    );

    rt.update(|state, _| {
        let model = &mut state.home.review;
        model.apply_answer(ReviewAnswer::Written { failure: None });
        assert!(matches!(model.take_action(), Some(Action::LoadDetail(_))));
        let mut detail = sample_detail(sample_mr(412, "Review"));
        if let Fetched::Ready(threads) = &mut detail.discussions {
            threads[0].notes[0].resolved = true;
        }
        model.apply_answer(ReviewAnswer::Detail { detail });
        model.draft.comment.replace_text("Ship it!");
    });
    rt.frame(0.);
    press(&mut rt, "live-review-comment-submit");
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::Write {
            request: RequestRef {
                project,
                iid: MergeRequestIid(412),
            },
            write: ReviewWrite::Comment {
                body: "Ship it!".to_owned(),
            },
        })
    );
}

#[test]
fn remote_review_tabs_pipeline_fix_merge_and_selection() {
    let project = project_path();
    let mut rt = remote_runtime(&project);

    press(&mut rt, "Changes");
    assert_eq!(rt.state.home.review.tab, Tab::Changes);
    press(&mut rt, "live-review-file-1");
    assert_eq!(rt.state.home.review.selected_file, 1);

    press(&mut rt, "Pipeline");
    assert_eq!(rt.state.home.review.tab, Tab::Pipeline);
    press(&mut rt, "live-review-fix-job-77");
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::FixJob {
            request: RequestRef {
                project: project.clone(),
                iid: MergeRequestIid(412),
            },
            job: JobId(77),
        })
    );

    press(&mut rt, "Commits");
    assert_eq!(rt.state.home.review.tab, Tab::Commits);

    rt.update(|s, _| {
        s.home.review.apply_answer(ReviewAnswer::Fixed {
            job: JobId(77),
            fix: FixOutcome::NoChat,
        });
    });
    rt.frame(0.);
    press(&mut rt, "live-review-merge");
    assert_eq!(rt.state.home.review.take_action(), None);
    press(&mut rt, "confirm-merge");
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::Write {
            request: RequestRef {
                project: project.clone(),
                iid: MergeRequestIid(412),
            },
            write: ReviewWrite::Merge {
                options: MergeOptions {
                    sha: Some(CommitSha("3f2c1a9deadbeef".to_owned())),
                    ..MergeOptions::default()
                },
            },
        })
    );

    press(&mut rt, "live-review-mr-409");
    assert_eq!(
        rt.state.home.review.selected_iid,
        Some(MergeRequestIid(409))
    );
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::LoadDetail(RequestRef {
            project,
            iid: MergeRequestIid(409),
        }))
    );
}

#[test]
fn signed_out_and_empty_connect_actions() {
    let mut initial = State::default();
    initial.home.review.apply_answer(ReviewAnswer::Connected {
        connection: ReviewConnection::SignedOut {
            reason: "Token expired".to_owned(),
        },
    });
    let mut rt = Runtime::new(
        initial,
        |state, cx| view(&state.home.review, &Group::default(), cx.window_size().0),
        (1200., 860.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);

    press(&mut rt, "live-review-signin-github");
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::SignIn(SignInWith::GithubDevice))
    );

    press(&mut rt, "live-review-signin-gitlab");
    assert_eq!(
        rt.state.home.review.take_action(),
        Some(Action::SignIn(SignInWith::Gitlab {
            method: GitlabSignIn::Browser,
        }))
    );

    press(&mut rt, "live-review-connect");
    assert_eq!(rt.state.home.review.take_action(), Some(Action::Connect));
}

#[test]
fn inline_code_and_diff_parsing() {
    let inline = crate::ui::markdown::Inline::parse("Uses `krad-runtime` and `Seq` here", 13.);
    assert_eq!(inline.text, "Uses krad-runtime and Seq here");
    assert_eq!(inline.spans.len(), 2);

    let diff = "@@ -10,2 +10,3 @@\n ctx\n-old\n+new1\n+new2";
    assert_eq!(change_delta(diff), "+2 −1");
    let rows = parse_diff_lines(diff);
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].kind, DiffLineKind::Hunk);
    assert_eq!(rows[1].kind, DiffLineKind::Context);
    assert_eq!(rows[2].kind, DiffLineKind::Delete);
    assert_eq!(rows[2].old_line, Some(11));
    assert_eq!(rows[3].kind, DiffLineKind::Add);
    assert_eq!(rows[3].new_line, Some(11));
    assert_eq!(rows[4].new_line, Some(12));

    assert_eq!(format_duration(Some(8.0)), "8s");
    assert_eq!(format_duration(Some(72.0)), "1m 12s");
    assert_eq!(format_duration(Some(3_660.0)), "1h 01m");
    assert_eq!(format_duration(None), "");
}
