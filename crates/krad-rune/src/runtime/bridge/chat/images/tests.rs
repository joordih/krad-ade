use super::*;
use crate::runtime::chat::feed::SharedChat;
use crate::runtime::chat::feed::SharedPage;
use crate::{features::chat as chat_view, runtime::bridge::Link};
use krad_domain::{AgentPreset, EnvironmentName, TerminalId};
use krad_protocol::{ChatState, ErrorCode, Event, Problem, Seq};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

fn key(name: &str) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(name.into()),
        terminal: TerminalId(1),
    }
}

fn summary(name: &str) -> Box<SharedChat> {
    Box::new(SharedChat {
        tail: SharedPage {
            chat: key(name),
            from: 0,
            len: 0,
            messages: crate::runtime::chat::feed::Messages::default(),
        },
        state: ChatState::new(AgentPreset::ClaudeCode),
        asks: Vec::new(),
    })
}

fn image(number: u8) -> ChatImage {
    ChatImage {
        path: PathBuf::from(format!("{number}.png")),
        format: ImageFormat::Png,
    }
}

fn pasted() -> Offer {
    Offer::Pasted(PastedImage {
        format: ImageFormat::Png,
        bytes: vec![1, 2, 3],
    })
}

fn setup() -> (Bridge, Receiver<Request>, Sender<Update>) {
    let (send, input) = channel();
    let (output, receive) = channel();
    let bridge = Bridge {
        link: Some(Link {
            send,
            receive,
            worker: None,
        }),
        connected: true,
        active: Some(key("a")),
        summary: Some(summary("a").into()),
        images_supported: true,
        ..Bridge::default()
    };
    (bridge, input, output)
}

fn offer(bridge: &mut Bridge, chat: &str, offers: &[Offer]) {
    bridge.offer_images(offers.to_vec(), 0, (&key(chat), chat_view::Seat::Main));
}

fn attaches(input: &Receiver<Request>) -> usize {
    input
        .try_iter()
        .filter(|request| matches!(request, Request::Images(Job::Attach(..))))
        .count()
}

#[test]
fn offers_reach_the_runtime_only_with_support() {
    let (mut bridge, input, _output) = setup();
    bridge.images_supported = false;
    offer(&mut bridge, "a", &[pasted()]);
    assert_eq!(attaches(&input), 0);

    bridge.images_supported = true;
    offer(&mut bridge, "a", &[pasted()]);
    assert!(
        matches!(input.try_recv(), Ok(Request::Images(Job::Attach(k, o, 0))) if k == key("a") && *o == pasted())
    );
    assert_eq!(bridge.attaching(&key("a")), 1);
}

#[test]
fn a_message_carries_at_most_the_image_limit() {
    let (mut bridge, input, _output) = setup();
    let offers = vec![pasted(); MAX_IMAGES + 2];
    offer(&mut bridge, "a", &offers);
    assert_eq!(attaches(&input), MAX_IMAGES);
    assert_eq!(bridge.errors.get(&key("a")), Some(&too_many()));

    let (mut bridge, input, _output) = setup();
    bridge.offer_images(
        vec![pasted(); 2],
        MAX_IMAGES - 1,
        (&key("a"), chat_view::Seat::Main),
    );
    assert_eq!(attaches(&input), 1);
}

#[test]
fn attached_images_go_out_with_the_next_message_and_stay_when_it_fails() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    offer(&mut bridge, "a", &[pasted(), pasted()]);
    assert_eq!(attaches(&input), 2);
    bridge.apply(&mut model, Update::ImageAttached(key("a"), image(1)));
    assert!(!bridge.submit(Some(key("a")), "wait".into(), &model.pictures()));
    bridge.apply(&mut model, Update::ImageAttached(key("a"), image(2)));
    bridge.apply(&mut model, Update::ImageAttached(key("a"), image(3)));
    assert_eq!(model.draft_text(), "image.png image.png ");
    assert_eq!(
        bridge.shown_images(&key("a"), &model.pictures()),
        [image(1), image(2)]
    );

    let text = model.outgoing_text();
    assert!(bridge.submit(Some(key("a")), text.clone(), &model.pictures()));
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Images(Job::Send(k, t, i)))
            if k == key("a") && t == text && i == [image(1), image(2)]
    ));
    bridge.apply(
        &mut model,
        Update::Delivered(key("a"), Err("refused".into())),
    );
    assert_eq!(
        bridge.shown_images(&key("a"), &model.pictures()),
        [image(1), image(2)]
    );

    let second = model.pictures().split_off(1);
    assert!(bridge.submit(Some(key("a")), "look".into(), &second));
    assert!(matches!(input.try_recv(), Ok(Request::Images(Job::Send(_, _, i))) if i == [image(2)]));
    bridge.apply(&mut model, Update::Delivered(key("a"), Ok(())));
    assert_eq!(
        bridge.shown_images(&key("a"), &["1.png".into(), "2.png".into()]),
        []
    );
    assert!(bridge.submit(Some(key("a")), "plain".into(), &[]));
    assert!(matches!(input.try_recv(), Ok(Request::Send(_, t)) if t == "plain"));
}

#[test]
fn each_chat_keeps_its_own_images_and_failures() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    offer(&mut bridge, "a", &[pasted(), pasted()]);
    assert_eq!(attaches(&input), 2);
    bridge.poll(&mut model, Some(key("b")), true);
    bridge.apply(&mut model, Update::ImageAttached(key("a"), image(1)));
    bridge.apply(&mut model, Update::ImageAttached(key("b"), image(9)));
    bridge.apply(
        &mut model,
        Update::AttachFailed(key("b"), None, "not ours".into()),
    );
    bridge.apply(
        &mut model,
        Update::AttachFailed(key("a"), Some(1), "disk full".into()),
    );
    assert_eq!(model.draft_text(), "");
    assert_eq!(bridge.drafts[&key("a")].draft_text(), "image.png ");
    assert_eq!(
        bridge.shown_images(&key("a"), &bridge.drafts[&key("a")].pictures()),
        [image(1)]
    );
    assert_eq!(bridge.attaching(&key("a")), 0);
    assert_eq!(
        bridge.errors.get(&key("a")).map(String::as_str),
        Some("disk full")
    );
    assert!(!bridge.errors.contains_key(&key("b")));
}

#[test]
fn going_read_only_settles_attaching_and_hides_support() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    offer(&mut bridge, "a", &[pasted()]);
    assert_eq!(attaches(&input), 1);
    bridge.apply(&mut model, Update::ReadOnly("Runtime disconnected".into()));
    assert!(!bridge.images_supported);
    assert_eq!(bridge.attaching(&key("a")), 0);
    bridge.apply(&mut model, Update::ImageAttached(key("a"), image(1)));
    assert_eq!(model.draft_text(), "");
}

#[test]
fn offers_are_read_within_the_limits() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        read(Offer::NoClipboardImage),
        Err(NO_CLIPBOARD_IMAGE.into())
    );
    let oversized = usize::try_from(MAX_IMAGE_BYTES)? + 1;
    let large = Offer::Pasted(PastedImage {
        format: ImageFormat::Png,
        bytes: vec![0; oversized],
    });
    assert_eq!(read(large), Err(too_large()));
    assert_eq!(
        read(Offer::File(PathBuf::from("notes.txt"))),
        Err(NOT_AN_IMAGE.into())
    );
    let path = std::env::temp_dir().join(format!("krad-rune-{}.jpg", krad_domain::new_uuid()));
    fs::write(&path, [255, 216, 255])?;
    let read_back = read(Offer::File(path.clone()));
    fs::remove_file(&path)?;
    assert_eq!(
        read_back,
        Ok(PastedImage {
            format: ImageFormat::Jpeg,
            bytes: vec![255, 216, 255]
        })
    );
    assert!(read(Offer::File(path)).is_err());
    Ok(())
}

#[test]
fn a_prompt_may_be_only_images_but_never_empty() {
    assert_eq!(prompt(" ", Vec::new()), Err(EMPTY_PROMPT.into()));
    assert_eq!(
        prompt(" see ", vec![image(1)]),
        Ok(Prompt::new("see", vec![Mention::Image(image(1))]))
    );
    assert!(prompt("", vec![image(1)]).is_ok());
}

#[test]
fn the_watch_hears_saved_images_and_chat_problems_only() -> Result<(), String> {
    let events = [
        EventKind::ChatImageAttached {
            chat: key("a"),
            image: image(1),
        },
        EventKind::Problem(Problem {
            scope: ProblemScope::Chat { chat: key("a") },
            code: ErrorCode::Unavailable,
            message: "disk full".into(),
        }),
        EventKind::Problem(Problem {
            scope: ProblemScope::Runtime,
            code: ErrorCode::Unavailable,
            message: "elsewhere".into(),
        }),
    ];
    let mut watch = Watch {
        feed: futures::stream::iter(events.into_iter().enumerate().map(|(seq, kind)| {
            Feed::Event(Event {
                seq: Seq(u64::try_from(seq).unwrap_or_default()),
                kind,
            })
        }))
        .chain(futures::stream::pending())
        .boxed(),
    };
    let heard_now = watch.poll()?;
    assert!(matches!(
        heard_now.as_slice(),
        [Update::ImageAttached(a, i), Update::AttachFailed(b, None, m)]
            if *a == key("a") && *i == image(1) && *b == key("a") && m == "disk full"
    ));
    watch.feed = futures::stream::empty().boxed();
    assert_eq!(watch.poll().err(), Some(STOPPED.into()));
    Ok(())
}

fn heard_within(watch: &mut Watch) -> Result<Vec<Update>, String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let heard_now = watch.poll()?;
        if !heard_now.is_empty() || std::time::Instant::now() >= deadline {
            return Ok(heard_now);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn rune_saves_attachments_only_after_the_profile_lock_is_acquired(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("krad-rune-images-{}", krad_domain::new_uuid()));
    let connection = crate::runtime::connection::connect_in(&root)?.ok_or("profile busy")?;
    assert!(crate::runtime::connection::connect_in(&root)?.is_none());
    assert!(!root.join("chat-images").exists());
    let client = &connection.client;
    let mut watch = Watch::start(client);
    attach(client, key("a"), pasted())?;
    let heard_now = heard_within(&mut watch)?;
    let saved = match heard_now.as_slice() {
        [Update::ImageAttached(chat, image)] if *chat == key("a") => fs::read(&image.path)?,
        _ => Vec::new(),
    };
    drop(watch);
    drop(connection);
    fs::remove_dir_all(&root)?;
    assert_eq!(saved, [1, 2, 3]);
    Ok(())
}

#[test]
fn first_message_never_sends_partial_attachments_and_keeps_the_draft() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    let chat = key("a");
    bridge.send_first(
        &mut model,
        &chat,
        "[Image #1: a.png] or [Image #2: b.png] or [Image #3: c.png]".into(),
        vec![pasted(), pasted(), pasted()],
    );
    assert!(model.sending());
    assert_eq!(attaches(&input), 1);
    bridge.apply(&mut model, Update::ImageAttached(chat.clone(), image(1)));
    assert_eq!(attaches(&input), 1);
    bridge.apply(
        &mut model,
        Update::AttachFailed(chat.clone(), None, "missing file".into()),
    );
    assert_eq!(attaches(&input), 1);
    bridge.apply(&mut model, Update::ImageAttached(chat.clone(), image(3)));
    assert!(input.try_recv().is_err());
    assert!(!model.sending());
    assert_eq!(model.draft_text(), "a.png or or c.png");
    assert_eq!(
        bridge.errors.get(&chat).map(String::as_str),
        Some("missing file")
    );
    assert_eq!(
        bridge.images_to_send(&chat, &model.pictures()),
        Some(vec![image(1), image(3)])
    );
}

#[test]
fn first_message_waits_for_the_original_chat_and_survives_rejection() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    model.restore_draft("untouched".into());
    let chat = key("b");
    bridge.send_first(
        &mut model,
        &chat,
        "see [Image #1: a.png]".into(),
        vec![pasted()],
    );
    assert_eq!(attaches(&input), 1);
    bridge.apply(&mut model, Update::ImageAttached(chat.clone(), image(1)));
    assert!(
        matches!(input.try_recv(),Ok(Request::Images(Job::Send(target,text,images))) if target==chat && text=="see [Image #1: a.png]" && images==[image(1)])
    );
    bridge.apply(
        &mut model,
        Update::Delivered(chat.clone(), Err("rejected".into())),
    );
    assert_eq!(bridge.drafts[&chat].draft_text(), "see a.png");
    assert!(!bridge.drafts[&chat].sending());
    assert_eq!(
        bridge.images_to_send(&chat, &bridge.drafts[&chat].pictures()),
        Some(vec![image(1)])
    );
    assert_eq!(model.draft_text(), "untouched");
}
