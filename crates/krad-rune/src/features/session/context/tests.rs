use super::*;
use crate::{
    features::session::{header::tests::session, view},
    runtime::profile::Group,
    test_support::{focused, press},
};
use rune::{Env, Runtime};

#[test]
fn readings_are_bounded_and_keep_compaction_drops() {
    let mut history = History::default();
    for n in 0..64 {
        for _ in 0..2 {
            history.record(&ChatContext {
                tokens: Some(n),
                window: Some(100),
                ..ChatContext::default()
            });
        }
    }
    history.record(&ChatContext {
        tokens: Some(10),
        window: Some(100),
        ..ChatContext::default()
    });
    assert_eq!(history.samples().len(), LIMIT);
    assert!(history.samples().ends_with(&[62, 63, 10]));
    let mut metrics = Metrics {
        tokens: Some(16_000),
        window: Some(200_000),
        ..Metrics::default()
    };
    assert!(ratio(metrics).is_some_and(|share| (share - 0.08).abs() < f32::EPSILON));
    metrics.window = Some(0);
    assert!(ratio(metrics).is_none());
    metrics.window = None;
    assert!(ratio(metrics).is_none());
}

const READOUT_OR_HIDE: [&str; 2] = ["Hide side panel", READOUT];

#[test]
fn context_is_one_more_tab_of_the_side_panel_at_both_widths() {
    for wide in [false, true] {
        let state = State {
            page: if wide {
                crate::Page::Session
            } else {
                crate::Page::Notes
            },
            ..State::default()
        };
        let mut rt = Runtime::new(
            state,
            |s, _| {
                let mut selected = session();
                selected.id = Some(krad_domain::SessionId(1));
                view(
                    &s.home.detail,
                    &s.home.chat,
                    &Group::default(),
                    &selected,
                    || ("Live", None),
                    &Frame {
                        width: if s.page == crate::Page::Session {
                            1280.
                        } else {
                            720.
                        },
                        metrics: Metrics {
                            tokens: Some(16_000),
                            window: Some(200_000),
                            ..Metrics::default()
                        },
                        samples: &[4000, 16000],
                        ..Frame::default()
                    },
                )
            },
            (if wide { 1280. } else { 720. }, 720.),
            Env::new(true, 1.),
        );
        rt.set_system_reduced_motion(true);
        rt.set_strict_keys(true);
        rt.frame(0.);
        assert!(rt.find("context-content").is_none());
        press(&mut rt, READOUT);
        rt.settle_all();
        assert!(rt.find("context-window").is_some());
        assert!(rt.find("context-bar-1").is_some());
        assert_eq!(rt.find("session-chat").is_some(), wide);
        assert!(rt.find("changes-content").is_none());
        press(&mut rt, READOUT_OR_HIDE[usize::from(wide)]);
        rt.settle_all();
        assert!(rt.find("session-side").is_none());
        assert!(rt.find(READOUT).is_some());
        if wide {
            press(&mut rt, READOUT);
            rt.settle_all();
            assert_eq!(focused(&rt).as_deref(), Some(TAB));
            for (tab, content) in [
                ("Files changed", "changes-content"),
                ("Terminal", "terminal-content"),
                (TAB, "context-content"),
            ] {
                press(&mut rt, tab);
                rt.settle_all();
                assert!(rt.find(content).is_some(), "{tab}");
                assert!(rt.find(TAB).is_some(), "the tab stays beside {tab}");
            }
            press(&mut rt, "close-side-Context");
            rt.settle_all();
            assert!(rt.find(TAB).is_none());
            assert!(rt.find("context-content").is_none());
            assert!(rt.find("session-side").is_some());
        }
    }
}
