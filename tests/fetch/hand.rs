//! The same work as pkgs/fetch written by hand: a blocking HTTP/1.1 client over `std` and rustls. The test
//! compares its outputs with fetch's over one local server, and bench/fetch compares time and memory.
use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Got {
    pub status: u16,
    pub body: Vec<u8>,
}

enum Conn {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Conn {
    fn socket(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(s) => &s.sock,
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

struct Reader<'a> {
    conn: &'a mut Conn,
    deadline: Instant,
    cancel: &'a AtomicBool,
    buf: &'a mut [u8],
    at: usize,
    have: usize,
}

impl Reader<'_> {
    fn fill(&mut self) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "deadline"));
        }
        self.conn.socket().set_read_timeout(Some(left))?;
        self.at = 0;
        self.have = self.conn.read(self.buf)?;
        Ok(self.have)
    }

    fn line(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        out.clear();
        loop {
            if self.at == self.have && self.fill()? == 0 {
                return Err(bad("cut line"));
            }
            let rest = &self.buf[self.at..self.have];
            match rest.iter().position(|&b| b == b'\n') {
                Some(n) => {
                    out.extend_from_slice(&rest[..=n]);
                    self.at += n + 1;
                    return Ok(());
                }
                None => {
                    out.extend_from_slice(rest);
                    self.at = self.have;
                }
            }
            if out.len() > 16384 {
                return Err(bad("long line"));
            }
        }
    }

    fn take(&mut self, mut n: usize, max: usize, out: &mut Vec<u8>) -> io::Result<()> {
        while n > 0 {
            if self.at == self.have && self.fill()? == 0 {
                return Err(bad("cut body"));
            }
            let k = n.min(self.have - self.at);
            if k > max - out.len() {
                return Err(bad("too large"));
            }
            out.extend_from_slice(&self.buf[self.at..self.at + k]);
            self.at += k;
            n -= k;
        }
        Ok(())
    }
}

pub struct Call<'a> {
    pub secure: bool,
    pub host: &'a str,
    pub port: u16,
    pub target: &'a str,
    pub ca: &'a [u8],
    pub range_from: Option<u64>,
    pub max_body: usize,
}

/// A connection kept from one request to the next, with its read buffer. `bench/fetch` compares it with
/// `conn_fetch`.
pub struct Kept {
    conn: Conn,
    buf: Vec<u8>,
}

pub fn fetch(call: &Call, timeout: Duration, cancel: &AtomicBool) -> io::Result<Got> {
    let deadline = Instant::now() + timeout;
    let mut kept = open(call, timeout)?;
    Ok(exchange(&mut kept, call, false, deadline, cancel)?.0)
}

/// `fetch` on the connection in `slot`, opened here if there is none, and left there if the reply allows it.
pub fn fetch_kept(
    slot: &mut Option<Kept>,
    call: &Call,
    timeout: Duration,
    cancel: &AtomicBool,
) -> io::Result<Got> {
    let deadline = Instant::now() + timeout;
    let mut kept = match slot.take() {
        Some(kept) => kept,
        None => open(call, timeout)?,
    };
    let (got, again) = exchange(&mut kept, call, true, deadline, cancel)?;
    if again {
        *slot = Some(kept);
    }
    Ok(got)
}

fn open(call: &Call, timeout: Duration) -> io::Result<Kept> {
    let address: SocketAddr = (call.host, call.port)
        .to_socket_addrs()?
        .find(|a| a.is_ipv4())
        .ok_or_else(|| bad("no address"))?;
    let socket = TcpStream::connect_timeout(&address, timeout)?;
    socket.set_nodelay(true)?;
    socket.set_write_timeout(Some(timeout))?;
    let conn = if call.secure {
        let mut roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        for cert in CertificateDer::pem_slice_iter(call.ca) {
            roots
                .add(cert.map_err(|_| bad("ca"))?)
                .map_err(|_| bad("ca"))?;
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(io::Error::other)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from(call.host.to_owned()).map_err(|_| bad("name"))?;
        let tls = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
        Conn::Tls(Box::new(StreamOwned::new(tls, socket)))
    } else {
        Conn::Plain(socket)
    };
    Ok(Kept {
        conn,
        buf: vec![0; 65536],
    })
}

/// One request and its reply; true if the connection may carry another.
fn exchange(
    kept: &mut Kept,
    call: &Call,
    keep: bool,
    deadline: Instant,
    cancel: &AtomicBool,
) -> io::Result<(Got, bool)> {
    let mut head = format!(
        "GET {} HTTP/1.1\r\nhost: {}:{}\r\n",
        call.target, call.host, call.port
    );
    match call.range_from {
        Some(from) => head.push_str(&format!(
            "accept-encoding: identity\r\nrange: bytes={from}-\r\n"
        )),
        None => head.push_str("accept-encoding: gzip, deflate, br\r\n"),
    }
    if !keep {
        head.push_str("connection: close\r\n");
    }
    head.push_str("\r\n");
    kept.conn.write_all(head.as_bytes())?;
    kept.conn.flush()?;

    let mut reader = Reader {
        conn: &mut kept.conn,
        deadline,
        cancel,
        buf: &mut kept.buf,
        at: 0,
        have: 0,
    };
    let mut line = Vec::new();
    let (status, length, chunked, stays) = loop {
        reader.line(&mut line)?;
        let mut stays = line.starts_with(b"HTTP/1.1");
        let status: u16 = std::str::from_utf8(line.get(9..12).ok_or_else(|| bad("status"))?)
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| bad("status"))?;
        let mut length = None;
        let mut chunked = false;
        loop {
            reader.line(&mut line)?;
            let field = line.trim_ascii_end();
            if field.is_empty() {
                break;
            }
            let colon = field
                .iter()
                .position(|&b| b == b':')
                .ok_or_else(|| bad("field"))?;
            let (name, value) = (&field[..colon], field[colon + 1..].trim_ascii());
            if name.eq_ignore_ascii_case(b"content-length") {
                length = std::str::from_utf8(value)
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok());
            } else if name.eq_ignore_ascii_case(b"transfer-encoding") {
                chunked = value.eq_ignore_ascii_case(b"chunked");
            } else if name.eq_ignore_ascii_case(b"connection") {
                stays = value.eq_ignore_ascii_case(b"keep-alive");
            }
        }
        if status >= 200 {
            break (status, length, chunked, stays);
        }
    };

    let mut body = Vec::new();
    let max = call.max_body;
    // a reply that ends with the connection leaves none to keep
    let framed = status == 204 || status == 304 || chunked || length.is_some();
    if status == 204 || status == 304 {
    } else if chunked {
        loop {
            reader.line(&mut line)?;
            let text = std::str::from_utf8(line.trim_ascii_end()).map_err(|_| bad("size"))?;
            let size = text.split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size, 16).map_err(|_| bad("size"))?;
            if size == 0 {
                loop {
                    reader.line(&mut line)?;
                    if line.trim_ascii_end().is_empty() {
                        break;
                    }
                }
                break;
            }
            reader.take(size, max, &mut body)?;
            reader.line(&mut line)?;
        }
    } else if let Some(length) = length {
        if length > max {
            return Err(bad("too large"));
        }
        reader.take(length, max, &mut body)?;
    } else {
        loop {
            if reader.at == reader.have && reader.fill()? == 0 {
                break;
            }
            let k = reader.have - reader.at;
            if k > max - body.len() {
                return Err(bad("too large"));
            }
            body.extend_from_slice(&reader.buf[reader.at..reader.have]);
            reader.at = reader.have;
        }
    }
    let again = stays && framed && reader.at == reader.have;
    Ok((Got { status, body }, again))
}
