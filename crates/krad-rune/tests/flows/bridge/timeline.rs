use super::{key, setup, summary, Request, SharedChat, Update};
use crate::{features::chat::PAGE_SIZE, State};
use krad_domain::{ChatMessage, Speaker};
use rune::{Env, Runtime};

const FRAME: f64 = 1. / 60.;
const LENGTH: usize = 7_077;

fn page(name: &str, count: usize) -> Box<SharedChat> {
    tail(name, count, LENGTH)
}

fn tail(name: &str, count: usize, total: usize) -> Box<SharedChat> {
    let mut chat = summary(name);
    chat.tail.len = total;
    chat.tail.from = total - count;
    chat.tail.messages = (chat.tail.from..total)
        .map(|i| {
            ChatMessage::new(
                Speaker::User,
                format!("Saved {i} {}", "hello ".repeat(i % 27)),
            )
        })
        .collect();
    chat
}

fn settle(rt: &mut Runtime<State>) {
    rt.frame(FRAME);
    for _ in 0..24 {
        rt.frame(FRAME);
    }
    rt.frame(FRAME);
}

fn scene() -> (
    Runtime<State>,
    std::sync::mpsc::Sender<Update>,
    std::sync::mpsc::Receiver<Request>,
) {
    let (bridge, input, output) = setup();
    let mut state = State::default();
    state.home.bridge = bridge;
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let home = &s.home;
            home.bridge
                .view(&home.chat, home.bridge.active.as_ref(), None, true)
                .1
                .unwrap_or_else(rune::el)
        },
        (720., 480.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    rt.set_strict_keys(true);
    (rt, output, input)
}

fn show(rt: &mut Runtime<State>, name: &str, count: usize) {
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.poll(&mut home.chat, Some(key(name)), true);
    });
    settle(rt);
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge
            .apply(&mut home.chat, Update::Chat(page(name, count)));
    });
    settle(rt);
}

#[test]
fn returning_to_a_chat_restores_the_message_and_its_pixel_offset() -> Result<(), &'static str> {
    let (mut rt, _output, _input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    assert!(rt.find("chat-message-7076").is_some());
    assert!(rt.find("chat-message-7029").is_none());
    let (x, y) = rt.find("chat-history").ok_or("missing chat")?;
    for _ in 0..10 {
        rt.wheel(x, y, 120.);
        rt.frame(FRAME);
    }
    for _ in 0..40 {
        rt.frame(FRAME);
    }
    let (focus, before) = (LENGTH - PAGE_SIZE..LENGTH)
        .find_map(|i| {
            let key = format!("chat-message-{i}");
            let ([_, y, _, _], _) = rt.presented(&key)?;
            (0.0..200.0).contains(&y).then_some((key, y))
        })
        .ok_or("missing middle message")?;
    assert!(rt.find("chat-message-7076").is_none());
    show(&mut rt, "b", PAGE_SIZE);
    assert!(rt.find("chat-message-7076").is_some());
    assert!(rt.find(&focus).is_none());
    show(&mut rt, "a", PAGE_SIZE);
    let after = rt.presented(&focus).ok_or("lost reading position")?.0[1];
    assert!((before - after).abs() < 1., "{before} vs {after}");
    Ok(())
}

#[test]
fn existing_runtime_pages_are_requested_once_before_provider_history() {
    let (mut bridge, input, _output) = setup();
    let mut model = crate::features::chat::Model::default();
    let mut first = page("a", PAGE_SIZE);
    first.state.earlier = true;
    bridge.apply(&mut model, Update::Chat(first));
    bridge.request_earlier(&key("a"));
    bridge.request_earlier(&key("a"));
    assert!(
        matches!(input.try_recv(), Ok(Request::Window(k, n)) if k == key("a") && n == 2 * PAGE_SIZE)
    );
    assert!(input.try_recv().is_err());
    bridge.apply(&mut model, Update::Chat(page("a", 2 * PAGE_SIZE)));
    bridge.request_earlier(&key("a"));
    assert!(
        matches!(input.try_recv(), Ok(Request::Window(k, n)) if k == key("a") && n == 3 * PAGE_SIZE)
    );
}

#[test]
fn earlier_pages_arrive_after_the_tab_reopens_without_losing_the_reading_position(
) -> Result<(), &'static str> {
    let (mut rt, _output, input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    rt.update(|_, tx| tx.scroll_to_instant("chat-history", 0., 0.));
    settle(&mut rt);
    crate::test_support::press(&mut rt, "chat-earlier");
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.poll(&mut home.chat, Some(key("a")), true);
    });
    assert!(matches!(input.try_recv(), Ok(Request::Window(_, n)) if n == 2 * PAGE_SIZE));
    show(&mut rt, "a", PAGE_SIZE * 2);
    rt.update(|_, tx| tx.scroll_key_to("chat-message-6990", -9.));
    settle(&mut rt);
    let before = rt
        .presented("chat-message-6990")
        .ok_or("missing older row")?
        .0[1];
    show(&mut rt, "b", PAGE_SIZE);
    show(&mut rt, "a", PAGE_SIZE);
    assert!(rt.find("chat-restoring").is_some());
    assert!(input
        .try_iter()
        .any(|r| matches!(r, Request::Window(k, n) if k == key("a") && n == 2 * PAGE_SIZE)));
    show(&mut rt, "a", PAGE_SIZE * 2);
    let after = rt.presented("chat-message-6990").ok_or("lost older row")?.0[1];
    assert!((before - after).abs() < 1., "{before} vs {after}");
    Ok(())
}

#[test]
fn provider_prepend_waits_for_the_runtime_page_before_allowing_another_request() {
    let (mut bridge, input, _output) = setup();
    let mut model = crate::features::chat::Model::default();
    let mut first = page("a", PAGE_SIZE);
    first.tail.from = 0;
    first.tail.len = PAGE_SIZE;
    first.state.earlier = true;
    bridge.apply(&mut model, Update::Chat(first));
    bridge.request_earlier(&key("a"));
    assert!(matches!(input.try_recv(), Ok(Request::Configure(..))));
    bridge.apply(&mut model, Update::Chat(page("a", PAGE_SIZE)));
    bridge.request_earlier(&key("a"));
    assert!(input.try_recv().is_err());
    bridge.apply(&mut model, Update::Chat(page("a", 2 * PAGE_SIZE)));
    bridge.request_earlier(&key("a"));
    assert!(matches!(input.try_recv(), Ok(Request::Window(_, n)) if n == 3 * PAGE_SIZE));
}

#[test]
fn returning_after_new_replies_requests_the_missing_anchor_once() -> Result<(), &'static str> {
    let (mut rt, _output, input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    rt.update(|_, tx| tx.scroll_key_to("chat-message-7033", -9.));
    settle(&mut rt);
    let anchor = "chat-message-7033";
    let before = rt.presented(anchor).ok_or("missing initial row")?.0[1];
    show(&mut rt, "b", PAGE_SIZE);
    let total = LENGTH + 16;
    let receive = |rt: &mut Runtime<State>, count| {
        rt.update(|s, _| {
            let home = &mut s.home;
            home.bridge.poll(&mut home.chat, Some(key("a")), true);
            home.bridge
                .apply(&mut home.chat, Update::Chat(tail("a", count, total)));
            home.bridge.poll(&mut home.chat, Some(key("a")), true);
        });
        settle(rt);
    };
    receive(&mut rt, PAGE_SIZE);
    assert!(rt.find("chat-restoring").is_some());
    receive(&mut rt, PAGE_SIZE);
    let requests: Vec<_> = input
        .try_iter()
        .filter_map(|r| match r {
            Request::Window(k, n) if k == key("a") => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(requests.len(), 1);
    assert!((total - 7033..=PAGE_SIZE + 16).contains(&requests[0]));
    receive(&mut rt, requests[0]);
    let after = rt.presented(anchor).ok_or("lost reading position")?.0[1];
    assert!((before - after).abs() < 1., "{before} vs {after}");
    Ok(())
}

#[test]
fn distant_history_reads_one_page_and_can_jump_to_latest() -> Result<(), &'static str> {
    let (mut rt, output, input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    rt.update(|_, tx| tx.scroll_key_to("chat-message-7033", -9.));
    settle(&mut rt);
    let anchor = "chat-message-7033";
    let before = rt.presented(anchor).ok_or("missing initial row")?.0[1];
    show(&mut rt, "b", PAGE_SIZE);
    let total = LENGTH + 5000;
    let poll = |rt: &mut Runtime<State>| {
        rt.update(|s, _| {
            let home = &mut s.home;
            home.bridge.poll(&mut home.chat, Some(key("a")), true);
        });
        settle(rt);
    };
    poll(&mut rt);
    output
        .send(Update::Chat(tail("a", PAGE_SIZE, total)))
        .map_err(|_| "missing bridge")?;
    poll(&mut rt);
    assert!(rt.find("chat-restoring").is_some());
    let deliver = |rt: &mut Runtime<State>| -> Result<usize, &'static str> {
        let mut end = None;
        for request in input.try_iter() {
            match request {
                Request::Window(..) => return Err("loaded intervening history"),
                Request::Seek(chat, before) if chat == key("a") && end.is_none() => {
                    end = Some(before);
                }
                Request::Seek(..) => return Err("unexpected extra page"),
                _ => {}
            }
        }
        let end = end.ok_or("no page requested")?;
        let source = tail("a", PAGE_SIZE, end);
        let page = krad_protocol::ChatPage {
            chat: key("a"),
            len: total,
            from: source.tail.from,
            messages: (0..PAGE_SIZE)
                .map(|i| source.tail.messages[i].clone())
                .collect(),
        };
        output
            .send(Update::Page(key("a"), end, Ok(page)))
            .map_err(|_| "missing bridge")?;
        poll(rt);
        Ok(end)
    };
    let end = deliver(&mut rt)?;
    let after = rt.presented(anchor).ok_or("lost anchor")?.0[1];
    assert!((before - after).abs() < 1., "{before} vs {after}");
    crate::test_support::press(&mut rt, "chat-next-page");
    poll(&mut rt);
    assert_eq!(deliver(&mut rt)?, end + PAGE_SIZE);
    assert!(rt.find(&format!("chat-message-{end}")).is_some());
    crate::test_support::press(&mut rt, "chat-prev-page");
    poll(&mut rt);
    assert_eq!(deliver(&mut rt)?, end);
    assert!(rt.find(&format!("chat-message-{}", end - 1)).is_some());
    crate::test_support::press(&mut rt, "chat-latest");
    settle(&mut rt);
    assert!(rt.find("chat-message-12076").is_some());
    assert!(rt.find("chat-paged").is_none());
    Ok(())
}

#[test]
fn a_failed_seek_returns_to_live_messages_and_keeps_the_draft() -> Result<(), &'static str> {
    let (mut rt, output, input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    rt.update(|s, tx| {
        s.home.chat.restore_draft("untouched".into());
        tx.scroll_key_to("chat-message-7033", -9.);
    });
    settle(&mut rt);
    show(&mut rt, "b", PAGE_SIZE);
    let poll = |rt: &mut Runtime<State>| {
        rt.update(|s, _| {
            let home = &mut s.home;
            home.bridge.poll(&mut home.chat, Some(key("a")), true);
        });
        settle(rt);
    };
    poll(&mut rt);
    output
        .send(Update::Chat(tail("a", PAGE_SIZE, LENGTH + 5000)))
        .map_err(|_| "missing bridge")?;
    poll(&mut rt);
    let end = input
        .try_iter()
        .find_map(|r| match r {
            Request::Seek(_, end) => Some(end),
            _ => None,
        })
        .ok_or("missing request")?;
    for (name, until) in [("b", end), ("a", end - 1)] {
        output
            .send(Update::Page(key(name), until, Err("stale".into())))
            .map_err(|_| "missing bridge")?;
        poll(&mut rt);
        assert!(rt.find("chat-restoring").is_some());
    }
    output
        .send(Update::Page(
            key("a"),
            end,
            Err("History unavailable".into()),
        ))
        .map_err(|_| "missing bridge")?;
    poll(&mut rt);
    assert!(rt.find("chat-message-12076").is_some());
    assert_eq!(rt.state.home.chat.draft_text(), "untouched");
    assert_eq!(
        rt.state
            .home
            .bridge
            .errors
            .get(&key("a"))
            .map(String::as_str),
        Some("History unavailable")
    );
    Ok(())
}

#[test]
fn context_requests_a_single_earlier_page_without_changing_the_draft() {
    use crate::{
        features::session::{
            self as live_session,
            header::{tests::session, Metrics},
            Frame,
        },
        test_support::press,
    };
    let (bridge, input, _output) = setup();
    let mut state = State::default();
    let home = &mut state.home;
    home.bridge = bridge;
    home.bridge
        .apply(&mut home.chat, Update::Chat(page("a", PAGE_SIZE)));
    home.chat.restore_draft("keep".into());
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let mut selected = session();
            selected.id = Some(krad_domain::SessionId(1));
            live_session::view(
                &s.home.detail,
                &s.home.chat,
                &crate::runtime::profile::Group::default(),
                &selected,
                || ("Live", None),
                &Frame {
                    width: 1280.,
                    metrics: Metrics {
                        tokens: Some(1000),
                        ..Metrics::default()
                    },
                    ..Frame::default()
                },
            )
        },
        (1280., 720.),
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(FRAME);
    press(&mut rt, "session-readout");
    let poll = |rt: &mut Runtime<State>| {
        rt.update(|s, tx| {
            let home = &mut s.home;
            home.detail.poll_context(&home.bridge, tx);
        });
        rt.frame(FRAME);
    };
    poll(&mut rt);
    assert!(!input.try_iter().any(|r| matches!(r, Request::Window(..))));
    press(&mut rt, "Load earlier context");
    poll(&mut rt);
    assert!(rt.find("context-loading").is_some());
    assert!(rt.find("Load earlier context").is_none());
    let windows = input
        .try_iter()
        .filter_map(|r| match r {
            Request::Window(k, count) => Some((k, count)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(windows, [(key("a"), 2 * PAGE_SIZE)]);
    rt.update(|s, _| {
        let h = &mut s.home;
        h.bridge
            .apply(&mut h.chat, Update::Chat(page("a", 2 * PAGE_SIZE)));
    });
    poll(&mut rt);
    assert!(rt.find("Load earlier context").is_some());
    assert_eq!(rt.state.home.chat.draft_text(), "keep");
}

#[test]
fn live_updates_preserve_the_reading_position_until_latest() -> Result<(), &'static str> {
    let (mut rt, output, input) = scene();
    show(&mut rt, "a", PAGE_SIZE);
    let anchor = "chat-message-7033";
    rt.update(|_, tx| tx.scroll_key_to(anchor, -9.));
    settle(&mut rt);
    let before = rt.presented(anchor).ok_or("missing initial row")?.0[1];
    for extra in [1, 4, 5, 100, 5000] {
        output
            .send(Update::Chat(tail("a", PAGE_SIZE, LENGTH + extra)))
            .map_err(|_| "missing bridge")?;
        rt.update(|s, _| {
            let home = &mut s.home;
            home.bridge.poll(&mut home.chat, Some(key("a")), true);
        });
        settle(&mut rt);
        let after = rt.presented(anchor).ok_or("lost reading position")?.0[1];
        assert!((before - after).abs() < 1., "{before} vs {after}");
    }
    assert!(!input
        .try_iter()
        .any(|r| matches!(r, Request::Window(..) | Request::Seek(..))));
    crate::test_support::press(&mut rt, "chat-latest");
    settle(&mut rt);
    assert!(rt.find("chat-message-12076").is_some());
    output
        .send(Update::Chat(tail("a", PAGE_SIZE, LENGTH + 5100)))
        .map_err(|_| "missing bridge")?;
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.poll(&mut home.chat, Some(key("a")), true);
    });
    settle(&mut rt);
    assert!(rt.find("chat-message-12176").is_some());
    assert!(rt.find("chat-paged").is_none());
    Ok(())
}

#[test]
fn older_pages_offer_citing_and_later_continues_where_the_page_ends() -> Result<(), &'static str> {
    let (bridge, _input, output) = setup();
    let mut state = State::default();
    state.home.bridge = bridge;
    let mut rt = Runtime::new(
        state,
        |s, cx| {
            let home = &s.home;
            let chat = home
                .bridge
                .view(&home.chat, home.bridge.active.as_ref(), None, true)
                .1;
            rune::col()
                .w_full()
                .h_full()
                .children(chat)
                .children(crate::features::chat::selection_menu(&home.chat, cx, true))
        },
        (720., 480.),
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    show(&mut rt, "a", PAGE_SIZE);
    let anchor = "chat-message-7033";
    rt.update(|_, tx| tx.scroll_key_to(anchor, -9.));
    settle(&mut rt);
    output
        .send(Update::Chat(tail("a", PAGE_SIZE, LENGTH + 5)))
        .map_err(|_| "missing bridge")?;
    rt.update(|s, _| {
        let home = &mut s.home;
        home.bridge.poll(&mut home.chat, Some(key("a")), true);
    });
    settle(&mut rt);
    assert!(rt.find("chat-paged").is_some());
    let (text, y) = (LENGTH - PAGE_SIZE..LENGTH)
        .find_map(|i| {
            let ([x, y, width, _], _) = rt.presented(&format!("chat-message-{i}"))?;
            (120.0..240.0)
                .contains(&y)
                .then_some((x + width - 80., y + 20.))
        })
        .ok_or("missing message")?;
    rt.pointer_down(text - 30., y);
    rt.pointer_move(text, y);
    rt.frame(FRAME);
    rt.pointer_up(text, y);
    settle(&mut rt);
    assert!(rt.find("Ask in side chat").is_some());
    let (x, y) = rt.find("Cite").ok_or("missing Cite")?;
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.state.home.chat.draft_text().starts_with("> "));
    assert!(rt.find("chat-paged").is_some());
    crate::test_support::press(&mut rt, "chat-next-page");
    settle(&mut rt);
    assert!(rt.find("chat-paged").is_none());
    assert!(rt.find(&format!("chat-message-{LENGTH}")).is_some());
    Ok(())
}
