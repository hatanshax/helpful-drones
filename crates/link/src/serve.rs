//! Lets programs in over TCP, each on a thread of its own.

use crate::session::{Session, Source};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};

/// Longest request, bytes. A mission written out is some tens of kilobytes.
const LONG: u64 = 4 << 20;

/// A place to call at: `HOST:PORT`, or just a port, which only programs on this computer reach.
pub fn listen(at: &str) -> std::io::Result<TcpListener> {
    at.parse::<u16>().map_or_else(|_| TcpListener::bind(at), |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)))
}

/// Serves everybody who calls, until the listener fails.
pub fn serve(listener: &TcpListener, source: &Source) -> std::io::Result<()> {
    loop {
        let (stream, _) = listener.accept()?;
        // Whatever else it needs to reach is found at the same address.
        let here = stream.local_addr()?.ip();
        let session = Session::new(source.clone(), here);
        std::thread::Builder::new().name("program".into()).spawn(move || {
            // It has gone, whatever the reason; nobody is left to tell.
            let _ = talk(stream, session);
        })?;
    }
}

fn talk(stream: TcpStream, mut session: Session) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut write = BufWriter::new(stream.try_clone()?);
    let mut read = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if read.by_ref().take(LONG).read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            continue;
        }
        serde_json::to_writer(&mut write, &session.answer(&line))?;
        write.write_all(b"\n")?;
        write.flush()?;
    }
}
