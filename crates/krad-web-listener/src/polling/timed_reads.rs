use std::io;
use std::net::TcpStream;
use std::time::Duration;

pub(crate) const READS_WAIT: bool = true;

pub(crate) fn prepare(socket: &TcpStream, wait: Duration) -> io::Result<()> {
    socket.set_read_timeout(Some(wait))
}
