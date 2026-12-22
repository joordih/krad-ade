use super::*;
#[test]
fn comment_drafts_follow_the_request_and_late_success_only_clears_the_sent_text() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);
    model.draft.comment.replace_text("First");
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Comment {
            body: "First".into(),
        },
    });
    assert!(model.take_command().is_some());
    model.draft.comment.replace_text("New text");
    model.select_remote(MergeRequestIid(409));
    assert_eq!(model.draft.comment.text, "");
    model.draft.comment.replace_text("First");
    model.apply_answered(answered(&place, ReviewAnswer::Written { failure: None }));
    assert_eq!(model.draft.comment.text, "First");
    assert!(model.busy.is_some());
    model.select_remote(MergeRequestIid(412));
    assert_eq!(model.draft.comment.text, "New text");
    model.select_remote(MergeRequestIid(409));
    assert_eq!(model.draft.comment.text, "First");
}

#[test]
fn replies_are_scoped_by_thread_and_request_even_with_matching_discussion_ids() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);
    let id = DiscussionId("thread".into());
    model.start_reply(id.clone());
    model.draft.reply.replace_text("A");
    model.start_reply(DiscussionId("other".into()));
    assert_eq!(model.draft.reply.text, "");
    model.draft.reply.replace_text("B");
    model.start_reply(id.clone());
    assert_eq!(model.draft.reply.text, "A");
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Reply {
            discussion: id.clone(),
            body: "A".into(),
        },
    });
    assert!(model.take_command().is_some());
    model.select_remote(MergeRequestIid(409));
    model.start_reply(id);
    model.draft.reply.replace_text("A");
    model.apply_answered(answered(&place, ReviewAnswer::Written { failure: None }));
    assert_eq!(model.draft.reply.text, "A");
    model.select_remote(MergeRequestIid(412));
    assert!(model.draft.reply_to.is_none());
    model.start_reply(DiscussionId("other".into()));
    assert_eq!(model.draft.reply.text, "B");
}

#[test]
fn refusal_from_another_request_does_not_revert_the_visible_approval() {
    let mut model = Model::default();
    let place = target("/code/app");
    model.open(place.clone());
    listed(&mut model, &place);
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Approve,
    });
    assert!(model.take_command().is_some());
    model.select_remote(MergeRequestIid(409));
    model.approved_local = Some(true);
    model.apply_refused("Forbidden".into());
    assert_eq!(model.approved_local, Some(true));
    assert!(model.busy.is_some());
    assert_eq!(model.error.as_deref(), Some("#412 · Forbidden"));
}

#[test]
fn leaving_review_and_returning_preserves_the_draft_only_for_the_same_repository() {
    let (mut bridge, _respond) = crate::runtime::bridge::Bridge::review_fixture();
    let mut model = Model::default();
    let place = target("/code/app");
    let mut tx = rune::Tx::default();
    model.open(place.clone());
    listed(&mut model, &place);
    model.draft.comment.replace_text("Not posted");
    bridge.poll_review(&mut model, Some(place.clone()), &mut tx);
    bridge.poll_review(&mut model, None, &mut tx);
    bridge.poll_review(&mut model, Some(place.clone()), &mut tx);
    listed(&mut model, &place);
    assert_eq!(model.draft.comment.text, "Not posted");
    model.open(target("/code/another"));
    assert_eq!(model.draft.comment.text, "");
}

#[test]
fn confirmation_after_leaving_review_only_clears_the_posted_draft() {
    let (mut bridge, respond) = crate::runtime::bridge::Bridge::review_fixture();
    let mut model = Model::default();
    let place = target("/code/app");
    let mut tx = rune::Tx::default();
    model.open(place.clone());
    listed(&mut model, &place);
    model.draft.comment.replace_text("Posted");
    model.start_reply(DiscussionId("other".into()));
    model.draft.reply.replace_text("Not posted");
    model.queue(Action::Write {
        request: request(412),
        write: ReviewWrite::Comment {
            body: "Posted".into(),
        },
    });
    assert!(bridge.poll_review(&mut model, Some(place.clone()), &mut tx));
    assert!(!bridge.poll_review(&mut model, None, &mut tx));
    assert!(respond(answered(
        &place,
        ReviewAnswer::Written { failure: None }
    )));
    assert!(bridge.poll_review(&mut model, None, &mut tx));
    assert_eq!(model.draft.comment.text, "");
    assert_eq!(model.draft.reply.text, "Not posted");
    assert!(model.take_command().is_none());
}
