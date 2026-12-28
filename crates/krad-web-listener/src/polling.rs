#[cfg(not(windows))]
#[path = "polling/timed_reads.rs"]
mod platform;
#[cfg(windows)]
#[path = "polling/non_blocking.rs"]
mod platform;

pub(crate) use platform::{prepare, READS_WAIT};
