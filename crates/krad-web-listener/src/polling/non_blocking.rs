use std::io;
use std::net::TcpStream;
use std::time::Duration;

pub(crate) const READS_WAIT: bool = false;

pub(crate) fn prepare(socket: &TcpStream, _wait: Duration) -> io::Result<()> {
    socket.set_nonblocking(true)
}
