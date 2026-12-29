use super::{Action, Model, COMMENT_CARD_BG, PRIMARY_FILL};
use crate::{
    ui::field::growing,
    ui::widgets::{c, font, hair, heading, label, space, strip, DARK, MUTED, SUB, WHITE},
    State,
};
use krad_domain::review::{Discussion, DiscussionId};
use krad_protocol::{RequestRef, ReviewConnection, ReviewWrite};
use rune::{col, row, text_input, El, TextEdit};

pub(super) const DISABLED_FILL: u32 = 0x3a_3a_3a;
const REPLY_HEIGHT: f32 = 44.;
pub(super) const COMPOSER_BORDER: u32 = 0xff_ff_ff_14;

impl Model {
    pub(super) fn writable(&self) -> bool {
        matches!(self.connection, Some(ReviewConnection::Ready { .. }))
    }

    pub(super) fn can_reply(&self, discussion: &Discussion) -> bool {
        self.writable()
            && !discussion.individual_note
            && discussion.notes.iter().any(|note| !note.system)
            && !self.is_discussion_shut(discussion)
    }

    pub(super) fn reply_open(&self, discussion: &DiscussionId) -> bool {
        self.draft.reply_to.as_ref() == Some(discussion)
    }

    pub(super) fn send_reply(&mut self, request: RequestRef) {
        if !self.writable() || self.busy.is_some() || !self.is_current(&request) {
            return;
        }
        let Some(discussion) = self.draft.reply_to.clone() else {
            return;
        };
        let body = self.draft.reply.text.trim().to_owned();
        if body.is_empty() {
            return;
        }
        self.queue(Action::Write {
            request,
            write: ReviewWrite::Reply { discussion, body },
        });
    }
}

pub(super) fn composer(
    index: usize,
    draft: &TextEdit,
    busy: bool,
    request_ref: Option<RequestRef>,
) -> El {
    let can_send = request_ref.is_some() && !busy && !draft.text.trim().is_empty();
    let input = growing(
        text_input(draft, font(13., 400.))
            .key(format!("live-review-reply-input-{index}"))
            .label("Reply")
            .placeholder("Write a reply…", c(MUTED))
            .color(c(WHITE))
            .on_edit(|s: &mut State| &mut s.home.review.draft.reply),
        REPLY_HEIGHT,
        0.,
    );
    let cancel = row()
        .key(format!("live-review-reply-cancel-{index}"))
        .label("Cancel")
        .role("button")
        .focusable(true)
        .h(28.)
        .px(10.)
        .radius(6.)
        .center()
        .hover_fill(hair())
        .on_press(|s: &mut State| s.home.review.cancel_reply())
        .child(label("Cancel", 13., SUB));
    let mut submit = row()
        .key(format!("live-review-reply-submit-{index}"))
        .label("Reply")
        .role("button")
        .h(28.)
        .px(12.)
        .radius(6.)
        .center()
        .fill(c(if can_send {
            PRIMARY_FILL
        } else {
            DISABLED_FILL
        }))
        .child(heading("Reply", 13.).color(c(if can_send { DARK } else { MUTED })));
    if let Some(request) = request_ref.filter(|_| can_send) {
        submit = submit
            .focusable(true)
            .on_press(move |s: &mut State| s.home.review.send_reply(request.clone()));
    }
    col()
        .key(format!("live-review-reply-{index}"))
        .mt(4.)
        .padding(10.)
        .gap(8.)
        .radius(8.)
        .fill(c(COMMENT_CARD_BG))
        .border(1., crate::ui::theme::overlay(COMPOSER_BORDER))
        .child(input)
        .child(strip(8.).child(space()).child(cancel).child(submit))
}

#[cfg(test)]
mod tests {
    use crate::{
        features::review::{
            tests::{project_path, remote_runtime, sample_detail, sample_mr},
            Action,
        },
        test_support::press,
        State,
    };
    use krad_domain::review::{DiscussionId, MergeRequestIid};
    use krad_protocol::{Fetched, RequestRef, ReviewAnswer, ReviewConnection, ReviewWrite};
    use rune::Runtime;

    fn request() -> RequestRef {
        RequestRef {
            project: project_path(),
            iid: MergeRequestIid(412),
        }
    }

    fn reply(body: &str) -> Action {
        Action::Write {
            request: request(),
            write: ReviewWrite::Reply {
                discussion: DiscussionId("disc-1".to_owned()),
                body: body.to_owned(),
            },
        }
    }

    const FRAME: f64 = 1. / 60.;
    const SETTLE_FRAMES: usize = 60;

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..SETTLE_FRAMES {
            rt.frame(FRAME);
        }
    }

    fn type_reply(rt: &mut Runtime<State>, body: &str) {
        rt.update(|state, _| state.home.review.draft.reply.replace_text(body));
        settle(rt);
    }

    #[test]
    fn a_reply_posts_to_its_thread_and_keeps_the_draft_until_it_lands() {
        let mut rt = remote_runtime(&project_path());
        rt.update(|state, _| state.home.review.draft.comment.replace_text("Keep me"));
        rt.frame(0.);

        press(&mut rt, "live-review-thread-reply-0");
        assert_eq!(
            rt.state.home.review.draft.reply_to,
            Some(DiscussionId("disc-1".to_owned()))
        );
        assert!(rt.find("live-review-thread-reply-0").is_none());
        press(&mut rt, "live-review-reply-submit-0");
        assert_eq!(rt.state.home.review.take_action(), None);

        type_reply(&mut rt, "  On it  ");
        press(&mut rt, "live-review-reply-submit-0");
        assert_eq!(rt.state.home.review.take_action(), Some(reply("On it")));

        rt.update(|state, _| {
            state.home.review.apply_answer(ReviewAnswer::Written {
                failure: Some("Forbidden".to_owned()),
            });
        });
        rt.frame(0.);
        assert_eq!(rt.state.home.review.error.as_deref(), Some("Forbidden"));
        assert_eq!(rt.state.home.review.draft.reply.text, "  On it  ");
        assert!(rt.find("live-review-reply-submit-0").is_some());

        press(&mut rt, "live-review-reply-submit-0");
        assert_eq!(rt.state.home.review.take_action(), Some(reply("On it")));
        rt.update(|state, _| {
            state
                .home
                .review
                .apply_refused("Runtime unavailable".to_owned());
        });
        rt.frame(0.);
        assert_eq!(rt.state.home.review.draft.reply.text, "  On it  ");

        press(&mut rt, "live-review-reply-submit-0");
        assert_eq!(rt.state.home.review.take_action(), Some(reply("On it")));
        rt.update(|state, _| {
            state
                .home
                .review
                .apply_answer(ReviewAnswer::Written { failure: None });
        });
        rt.frame(0.);
        let review = &mut rt.state.home.review;
        assert_eq!(review.draft.reply_to, None);
        assert_eq!(review.draft.reply.text, "");
        assert_eq!(review.draft.comment.text, "Keep me");
        assert_eq!(review.take_action(), Some(Action::LoadDetail(request())));
    }

    #[test]
    fn cancelling_discards_the_reply_and_switching_hides_it() {
        let mut rt = remote_runtime(&project_path());
        press(&mut rt, "live-review-thread-reply-0");
        type_reply(&mut rt, "Draft");
        press(&mut rt, "live-review-reply-cancel-0");
        assert_eq!(rt.state.home.review.draft.reply_to, None);
        assert_eq!(rt.state.home.review.draft.reply.text, "");

        press(&mut rt, "live-review-thread-reply-0");
        type_reply(&mut rt, "Draft");
        press(&mut rt, "live-review-mr-409");
        assert_eq!(rt.state.home.review.draft.reply_to, None);
        assert_eq!(rt.state.home.review.draft.reply.text, "");
    }

    #[test]
    fn replies_are_offered_only_on_open_threads_while_signed_in() {
        let mut rt = remote_runtime(&project_path());
        let Fetched::Ready(discussions) =
            sample_detail(sample_mr(412, "Split runtime")).discussions
        else {
            unreachable!()
        };
        let mut note = discussions[0].clone();
        note.individual_note = true;
        assert!(rt.state.home.review.can_reply(&discussions[0]));
        assert!(!rt.state.home.review.can_reply(&note));

        rt.update(|state, _| {
            state.home.review.resolved_local.insert("disc-1".to_owned());
        });
        rt.frame(0.);
        assert!(rt.find("live-review-thread-reply-0").is_none());

        rt.update(|state, _| {
            let review = &mut state.home.review;
            review.resolved_local.clear();
            review.start_reply(DiscussionId("disc-1".to_owned()));
            review.draft.reply.replace_text("Late");
            review.connection = Some(ReviewConnection::SignedOut {
                reason: "Signed out of GitLab.".to_owned(),
            });
            review.send_reply(request());
        });
        rt.frame(0.);
        assert_eq!(rt.state.home.review.take_action(), None);
        assert!(rt.find("live-review-thread-reply-0").is_none());
        assert!(rt.find("live-review-reply-submit-0").is_none());
        assert_eq!(rt.state.home.review.draft.reply.text, "Late");
    }

    #[test]
    fn disconnected_bridge_never_replays_a_reply_on_reconnect() {
        use crate::features::review::Target;
        use krad_domain::{AgentPreset, EnvironmentName};
        let mut rt = remote_runtime(&project_path());
        let target = Target {
            environment: EnvironmentName::new("main".to_owned()),
            root: "/project".into(),
            harness: AgentPreset::ClaudeCode,
        };
        press(&mut rt, "live-review-thread-reply-0");
        type_reply(&mut rt, "Still a draft");
        press(&mut rt, "live-review-reply-submit-0");
        rt.update(|state, tx| {
            let home = &mut state.home;
            assert!(home.review.pending.contains(&reply("Still a draft")));
            assert!(home
                .bridge
                .poll_review(&mut home.review, Some(target.clone()), tx));
            home.review.send_reply(request());
            assert_eq!(home.review.take_action(), None);
        });
        settle(&mut rt);
        assert!(rt.find("live-review-reply-submit-0").is_none());
        assert!(rt.find("live-review-connect").is_none());
        let model = &mut rt.state.home.review;
        model.open(target);
        assert_eq!(model.take_action(), Some(Action::Probe));
        assert_eq!(model.take_action(), Some(Action::Connect));
        assert_eq!(model.take_action(), None);
        assert_eq!(model.draft.reply.text, "Still a draft");
    }

    #[test]
    fn reconnect_keeps_the_reply_only_for_the_same_project_and_request() {
        let mut rt = remote_runtime(&project_path());
        press(&mut rt, "live-review-thread-reply-0");
        type_reply(&mut rt, "Review again before sending");
        let model = &mut rt.state.home.review;
        let target = crate::features::review::Target {
            environment: krad_domain::EnvironmentName::new("main".to_owned()),
            root: "/project".into(),
            harness: krad_domain::AgentPreset::ClaudeCode,
        };
        model.open(target.clone());
        let listed = |project| ReviewAnswer::Listed {
            listed: Fetched::Ready(krad_protocol::ListedRequests {
                project,
                requests: vec![sample_mr(412, "Split runtime")],
            }),
        };
        model.disconnect();
        model.open(target.clone());
        model.apply_answer(listed(project_path()));
        assert_eq!(model.draft.reply.text, "Review again before sending");
        model.disconnect();
        model.open(target);
        model.apply_answer(listed(
            "another/project".parse().unwrap_or_else(|_| unreachable!()),
        ));
        assert!(model.draft.reply_to.is_none());
        assert_eq!(model.draft.reply.text, "");
    }
}
