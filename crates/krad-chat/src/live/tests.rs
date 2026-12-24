use super::*;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

#[test]
fn a_live_config_never_prints_the_bus_token() {
    let token = "s3cr3t-bus-token";
    let config = LiveConfig {
        runner: Runner::Native(PathBuf::from("claude")),
        model: None,
        cwd: PathBuf::from("/work"),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars(vec![("KRAD_ADE_TOKEN".to_owned(), token.to_owned())]),
        tools_cli: None,
        usage_budget: std::sync::Arc::default(),
    };
    let printed = format!("{config:?}");
    assert!(printed.contains("KRAD_ADE_TOKEN"));
    assert!(!printed.contains(token));
}

#[test]
fn session_ids_are_distinct_version_4_uuids() {
    let (first, second) = (new_session_id(), new_session_id());
    assert_ne!(first, second);
    let id = first.as_str();
    let groups: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(groups, [8, 4, 4, 4, 12]);
    assert_eq!(id.chars().nth(14), Some('4'));
    assert!(id.chars().nth(19).is_some_and(|ch| "89ab".contains(ch)));
}

#[test]
fn only_the_stderr_tail_is_kept() {
    let tail = Mutex::new(String::new());
    let noisy = "x".repeat(STDERR_TAIL_CHARS * 3);
    keep_stderr_tail(format!("{noisy}\nlast line\n").as_bytes(), &tail);
    let kept = tail.into_inner().unwrap_or_default();
    assert!(kept.ends_with("last line\n"));
    assert!(kept.chars().count() <= STDERR_TAIL_CHARS + 1);
}

struct Probe {
    stops: Arc<std::sync::atomic::AtomicUsize>,
    dropped: Arc<AtomicBool>,
    deferred: bool,
}

impl LiveHarness for Probe {
    fn order(&self, _: Order) {}

    fn is_alive(&self) -> bool {
        true
    }

    fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }

    fn deferred_cleanup(&self) -> bool {
        self.deferred
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

fn probe(
    deferred: bool,
) -> (
    LiveChat,
    Arc<std::sync::atomic::AtomicUsize>,
    Arc<AtomicBool>,
) {
    let stops = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let dropped = Arc::new(AtomicBool::new(false));
    (
        LiveChat {
            harness: Box::new(Probe {
                stops: Arc::clone(&stops),
                dropped: Arc::clone(&dropped),
                deferred,
            }),
            finished: AtomicBool::new(false),
        },
        stops,
        dropped,
    )
}

#[test]
fn retiring_stops_the_chat_and_drops_a_harness_without_deferred_cleanup() {
    let (chat, stops, dropped) = probe(false);
    let retired = chat.retire();
    assert!(retired.is_none());
    assert_eq!(stops.load(Ordering::SeqCst), 1);
    assert!(dropped.load(Ordering::SeqCst));
}

#[test]
fn retiring_keeps_a_deferred_harness_after_stopping_it() {
    let (chat, stops, dropped) = probe(true);
    let retired = chat
        .retire()
        .unwrap_or_else(|| unreachable!("the deferred harness is kept"));
    assert_eq!(stops.load(Ordering::SeqCst), 1);
    assert!(!dropped.load(Ordering::SeqCst));
    retired.shutdown(Instant::now());
    assert_eq!(stops.load(Ordering::SeqCst), 2);
    drop(retired);
    assert!(dropped.load(Ordering::SeqCst));
}
