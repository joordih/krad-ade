#[cfg(unix)]
mod daemon;
#[cfg(feature = "runtime")]
mod hosted;
#[cfg(unix)]
mod journal;
#[cfg(unix)]
mod listing;
#[cfg(any(unix, feature = "runtime"))]
mod pairings;
#[cfg(unix)]
mod piped;
#[cfg(unix)]
mod process;
#[cfg(unix)]
mod pty;
#[cfg(unix)]
mod restart;
#[cfg(all(unix, not(feature = "runtime")))]
#[path = "serving/processes_only.rs"]
mod serving;
#[cfg(all(unix, feature = "runtime"))]
#[path = "serving/with_runtime.rs"]
mod serving;
#[cfg(all(test, unix))]
mod tests;
#[cfg(unix)]
mod verbs;

#[cfg(unix)]
pub use daemon::RunnerDaemon;
#[cfg(all(unix, feature = "runtime"))]
pub use hosted::{bind_runtime_socket, OwnDaemon, RunnerProfile, RUNNER_ENVIRONMENT};
#[cfg(feature = "runtime")]
pub use hosted::{Listener, RedeemRefusal, RuntimeServer, Stream};
#[cfg(feature = "runtime")]
pub use krad_runtime::{RuntimeHandle, WaitError};
#[cfg(any(unix, feature = "runtime"))]
pub use pairings::pair_over_ssh;
#[cfg(all(unix, feature = "runtime"))]
pub use serving::serve_runner;
#[cfg(unix)]
pub use serving::Transport;
#[cfg(unix)]
pub use verbs::{run_runner_verb, run_runner_verb_with};

#[cfg(not(unix))]
#[must_use]
pub fn run_runner_verb(_verb: &str, _rest: &[String]) -> Option<i32> {
    None
}
