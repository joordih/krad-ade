#[cfg(unix)]
mod unix;

#[cfg(unix)]
pub use unix::bind_runtime_socket;

use std::io::{self, Read, Write};
use std::time::Duration;

pub trait Stream: Read + Write + Send + Sized + 'static {
    /// # Errors
    ///
    /// Fails when the connection cannot be shared with another thread.
    fn try_clone(&self) -> io::Result<Self>;

    /// # Errors
    ///
    /// Fails when the connection cannot apply the read timeout.
    fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()>;

    fn close(&self);
}

pub trait Listener {
    type Stream: Stream;

    /// # Errors
    ///
    /// Fails when no connection could be accepted.
    fn accept(&self) -> io::Result<Self::Stream>;
}
