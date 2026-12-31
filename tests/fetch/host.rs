//! pkgs/fetch against HTTP and HTTPS servers and HTTP, HTTPS and SOCKS5 proxies on loopback.
// probe.pruv calls back into this crate by that name
extern crate self as probe_host;

mod conn_host;
mod hand;
mod pki;
mod probe;
mod stream_host;

pub use conn_host::on_reply;

pub fn other_stop() -> Cancel {
    new_cancel(-1)
}

pub fn drop_stop(_stop: Cancel) {}
pub use stream_host::{on_head, on_piece};

use probe::{
    pruv_p_t_2_5_fetch_5_Reply as Reply, pruv_p_t_2_5_fetch_6_Header as Header,
    pruv_p_t_2_5_fetch_7_Failure as Failure, pruv_p_t_2_5_fetch_7_Request as Request,
    pruv_p_t_2_5_fetch_9_ProxyKind as ProxyKind, whole as fetch,
};
use pki::{pki_named, Pki};
use pruv_fs::{new_cancel, share_cancel, Cancel};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// An address, not `localhost`: that name is tried as ::1 first, where nothing listens here, and a connect to a
// closed loopback port can now and then reach itself.
const HOST: &str = "127.0.0.1";

trait Wire: Read + Write {
    /// Ends the reply: `clean` sends close_notify over TLS.
    fn finish(&mut self, clean: bool);
}

impl Wire for TcpStream {
    fn finish(&mut self, _clean: bool) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

/// TLS over a socket, or over another TLS (an origin behind an https proxy).
impl<S: Wire> Wire for StreamOwned<ServerConnection, S> {
    fn finish(&mut self, clean: bool) {
        if clean {
            self.conn.send_close_notify();
        }
        while self.conn.wants_write() {
            if self.conn.write_tls(&mut self.sock).is_err() {
                break;
            }
        }
        let _ = self.sock.flush();
        self.sock.finish(clean);
    }
}

impl Wire for Box<dyn Wire> {
    fn finish(&mut self, clean: bool) {
        (**self).finish(clean);
    }
}

fn certificates(years: (i32, i32)) -> Pki {
    pki_named(HOST, years, rustls::DEFAULT_VERSIONS)
}

fn accept(listener: &TcpListener) -> TcpStream {
    let (sock, _) = listener.accept().unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    sock.set_write_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    sock
}

/// `wire` behind one more TLS server, if there is a configuration for one.
fn over(wire: Box<dyn Wire>, tls: Option<Arc<ServerConfig>>) -> Box<dyn Wire> {
    match tls {
        None => wire,
        Some(config) => Box::new(StreamOwned::new(
            ServerConnection::new(config).unwrap(),
            wire,
        )),
    }
}

fn wrap(sock: TcpStream, tls: Option<&Pki>) -> Box<dyn Wire> {
    over(Box::new(sock), tls.map(|p| p.server.clone()))
}

/// The head of one request, and its body by content-length. Empty if the client went away.
fn read_request(wire: &mut dyn Wire) -> Vec<u8> {
    let mut got = Vec::new();
    let mut buf = [0; 65536];
    loop {
        if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&got[..end]).to_ascii_lowercase();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .map_or(0, |v| v.parse().unwrap());
            if got.len() >= end + 4 + length {
                return got;
            }
        }
        match wire.read(&mut buf) {
            Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
            _ => return Vec::new(),
        }
    }
}

/// Reads until the client closes, so this side never resets the connection.
fn drain(wire: &mut dyn Wire) {
    let mut buf = [0; 4096];
    while let Ok(1..) = wire.read(&mut buf) {}
}

fn listen() -> (TcpListener, i64) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = i64::from(listener.local_addr().unwrap().port());
    (listener, port)
}

/// A server for one connection: reads the request, writes `pieces` one at a time and ends. The thread
/// returns the request.
fn origin(tls: Option<&Pki>, pieces: Vec<Vec<u8>>, clean: bool) -> (i64, JoinHandle<Vec<u8>>) {
    let (listener, port) = listen();
    let tls = tls.map(|p| Pki {
        ca: p.ca.clone(),
        leaf: p.leaf.clone(),
        server: p.server.clone(),
    });
    let thread = thread::spawn(move || {
        let mut wire = wrap(accept(&listener), tls.as_ref());
        let request = read_request(&mut *wire);
        if !request.is_empty() {
            for piece in pieces {
                if wire.write_all(&piece).is_err() || wire.flush().is_err() {
                    break;
                }
            }
        }
        wire.finish(clean);
        drain(&mut *wire);
        request
    });
    (port, thread)
}

fn answer(reply: &[u8]) -> (i64, JoinHandle<Vec<u8>>) {
    origin(None, vec![reply.to_vec()], true)
}

fn get(port: i64) -> Request {
    Request {
        secure: false,
        host: HOST.to_string(),
        port,
        method: "GET".to_string(),
        target: "/file?x=1".to_string(),
        headers: Vec::new(),
        body: Vec::new(),
        range_from: -1,
        proxy_kind: ProxyKind::Http,
        proxy_host: String::new(),
        proxy_port: 0,
        proxy_auth: String::new(),
        proxy_user: String::new(),
        proxy_password: String::new(),
        extra_ca: Vec::new(),
        max_body: 64 << 20,
        keep_coded: false,
    }
}

fn get_tls(port: i64, p: &Pki) -> Request {
    Request {
        secure: true,
        extra_ca: p.ca.clone(),
        ..get(port)
    }
}

fn run(request: &Request) -> Reply {
    fetch(&new_cancel(-1), request, 20_000)
}

fn field<'a>(reply: &'a Reply, name: &str) -> Option<&'a [u8]> {
    reply.fields.iter().find_map(|f| {
        let at = |lo: i64, hi: i64| &reply.head[lo as usize..hi as usize];
        at(f.name_lo, f.name_hi)
            .eq_ignore_ascii_case(name.as_bytes())
            .then(|| at(f.value_lo, f.value_hi))
    })
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

/// A reply with a content-length, plus the extra field lines.
fn sized(status: &str, extra: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 {status}\r\n{extra}content-length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

fn chunked(body: &[u8], size: usize) -> Vec<u8> {
    let mut out = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n".to_vec();
    for part in body.chunks(size) {
        out.extend_from_slice(format!("{:x};ext=1\r\n", part.len()).as_bytes());
        out.extend_from_slice(part);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"0\r\nx-trailer: yes\r\n\r\n");
    out
}

/// `chunked` with a gzip Content-Encoding.
fn gzip_chunked(body: &[u8], size: usize) -> Vec<u8> {
    let out = chunked(body, size);
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    [&out[..at], b"\r\ncontent-encoding: gzip", &out[at..]].concat()
}

fn close_delimited(body: &[u8]) -> Vec<u8> {
    let mut out = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
    out.extend_from_slice(body);
    out
}

/// Cut into pieces of `size` bytes, so lines and chunk sizes arrive in parts.
fn pieces(bytes: &[u8], size: usize) -> Vec<Vec<u8>> {
    bytes.chunks(size).map(<[u8]>::to_vec).collect()
}

fn ok(reply: &Reply, status: i64, body: &[u8]) {
    assert_eq!(
        (reply.error, reply.net, reply.tls, reply.status),
        (Failure::No, 0, 0, status)
    );
    assert_eq!(reply.body.len(), body.len());
    assert!(reply.body == body, "body differs");
}

fn hand_call<'a>(request: &'a Request) -> hand::Call<'a> {
    hand::Call {
        secure: request.secure,
        host: &request.host,
        port: request.port as u16,
        target: &request.target,
        ca: &request.extra_ca,
        range_from: u64::try_from(request.range_from).ok(),
        max_body: request.max_body as usize,
    }
}

/// Both clients against the same reply.
fn same_as_hand(tls: Option<&Pki>, reply: Vec<Vec<u8>>, status: i64, body: &[u8]) {
    let request_to = |port| match tls {
        None => get(port),
        Some(p) => get_tls(port, p),
    };
    let (port, server) = origin(tls, reply.clone(), true);
    let got = run(&request_to(port));
    let seen = server.join().unwrap();
    ok(&got, status, body);

    let (port, server) = origin(tls, reply, true);
    let request = request_to(port);
    let theirs = hand::fetch(
        &hand_call(&request),
        Duration::from_secs(20),
        &AtomicBool::new(false),
    )
    .unwrap();
    let seen_by_hand = server.join().unwrap();
    assert_eq!(i64::from(theirs.status), got.status);
    assert!(theirs.body == got.body, "the two clients differ");
    // the same request apart from the port
    assert_eq!(seen.len(), seen_by_hand.len());
}

fn framings(tls: Option<&Pki>) {
    let body = pattern(300_000);
    same_as_hand(
        tls,
        vec![sized("200 OK", "x-kind: a\r\n", &body)],
        200,
        &body,
    );
    same_as_hand(tls, vec![sized("404 Not Found", "", b"no")], 404, b"no");
    same_as_hand(tls, vec![chunked(&body, 4000)], 200, &body);
    same_as_hand(tls, vec![close_delimited(&body)], 200, &body);
    // every line, size and trailer cut apart
    let small = pattern(600);
    same_as_hand(tls, pieces(&chunked(&small, 37), 3), 200, &small);
    same_as_hand(tls, pieces(&sized("200 OK", "", &small), 1), 200, &small);
    // an interim reply first
    let mut interim = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\n".to_vec();
    interim.extend_from_slice(&sized("200 OK", "", b"done"));
    same_as_hand(tls, vec![interim], 200, b"done");
    let (port, server) = origin(tls, vec![sized("204 No Content", "", b"")], true);
    let request = match tls {
        None => get(port),
        Some(p) => get_tls(port, p),
    };
    ok(&run(&request), 204, b"");
    server.join().unwrap();
}

fn requests() {
    let (port, server) = answer(&sized("200 OK", "X-Kind: A\r\n", b"hi"));
    let reply = run(&get(port));
    ok(&reply, 200, b"hi");
    assert_eq!(field(&reply, "x-kind"), Some(&b"A"[..]));
    assert_eq!(field(&reply, "content-length"), Some(&b"2"[..]));
    assert_eq!((reply.minor, reply.encoding, reply.range_size), (1, 0, -1));
    let want = format!(
        "GET /file?x=1 HTTP/1.1\r\nhost: {HOST}:{port}\r\n\
         accept-encoding: gzip, deflate, br\r\nconnection: close\r\n\r\n"
    );
    assert_eq!(String::from_utf8(server.join().unwrap()).unwrap(), want);
    assert_eq!(reply.sent, want.len() as i64);

    // a body, the caller's own fields and accept-encoding
    let (port, server) = answer(&sized("201 Created", "", b""));
    let body = pattern(200_000);
    let header = |name: &str, value: &str| Header {
        name: name.to_string(),
        value: value.to_string(),
    };
    let reply = run(&Request {
        method: "POST".to_string(),
        headers: vec![header("x-a", "1"), header("Accept-Encoding", "identity")],
        body: body.clone(),
        ..get(port)
    });
    ok(&reply, 201, b"");
    let seen = server.join().unwrap();
    let head = format!(
        "POST /file?x=1 HTTP/1.1\r\nhost: {HOST}:{port}\r\nx-a: 1\r\n\
         Accept-Encoding: identity\r\ncontent-length: 200000\r\nconnection: close\r\n\r\n"
    );
    assert_eq!(&seen[..head.len()], head.as_bytes());
    assert!(seen[head.len()..] == body[..]);
    assert_eq!(reply.sent, seen.len() as i64);

    // a redirect is handed back: the server takes one connection only
    let (port, server) = answer(&sized(
        "302 Found",
        "location: http://127.0.0.1:1/x\r\n",
        b"moved",
    ));
    let reply = run(&get(port));
    ok(&reply, 302, b"moved");
    assert_eq!(
        field(&reply, "location"),
        Some(&b"http://127.0.0.1:1/x"[..])
    );
    server.join().unwrap();

    // HEAD has no body whatever the length says
    let (port, server) = answer(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n");
    let reply = run(&Request {
        method: "HEAD".to_string(),
        ..get(port)
    });
    ok(&reply, 200, b"");
    server.join().unwrap();
}

/// Requests refused before any connection is made.
fn refused_requests() {
    let (listener, port) = listen();
    listener.set_nonblocking(true).unwrap();
    let header = |name: &str, value: &str| Header {
        name: name.to_string(),
        value: value.to_string(),
    };
    let with_header = |name: &str, value: &str| Request {
        headers: vec![header(name, value)],
        ..get(port)
    };
    let proxied = |host: &str, auth: &str| Request {
        proxy_host: host.to_string(),
        proxy_port: port,
        proxy_auth: auth.to_string(),
        ..get(port)
    };
    let mut bad = vec![
        Request {
            target: "/a\r\nx: 1".to_string(),
            ..get(port)
        },
        Request {
            target: "/a b".to_string(),
            ..get(port)
        },
        Request {
            target: "http://localhost/".to_string(),
            ..get(port)
        },
        Request {
            target: String::new(),
            ..get(port)
        },
        Request {
            method: "GET /x".to_string(),
            ..get(port)
        },
        Request {
            method: "GET\r\n".to_string(),
            ..get(port)
        },
        Request {
            method: "CONNECT".to_string(),
            ..get(port)
        },
        Request {
            host: "localhost\r\nx: 1".to_string(),
            ..get(port)
        },
        Request {
            host: String::new(),
            ..get(port)
        },
        Request {
            port: 0,
            ..get(port)
        },
        Request {
            port: 65536,
            ..get(port)
        },
        Request {
            max_body: -1,
            ..get(port)
        },
        Request {
            range_from: -2,
            ..get(port)
        },
        with_header("x-a", "1\r\nx-b: 2"),
        with_header("x-a\r\nx-b", "1"),
        with_header("x a", "1"),
        proxied("localhost\r\n", ""),
        proxied("localhost", "Basic a\r\nx: 1"),
    ];
    for name in [
        "Host",
        "content-length",
        "Transfer-Encoding",
        "connection",
        "upgrade",
        "RANGE",
        "proxy-authorization",
    ] {
        bad.push(with_header(name, "1"));
    }
    // credentials that do not fit the kind of proxy, or SOCKS cannot carry
    let long = "u".repeat(256);
    for (kind, auth, user, password) in [
        (ProxyKind::Http, "", "u", "p"),
        (ProxyKind::Http, "", "u", ""),
        (ProxyKind::Http, "", "", "p"),
        (ProxyKind::Https, "", "u", "p"),
        (ProxyKind::Https, "", "u", ""),
        (ProxyKind::Https, "", "", "p"),
        (ProxyKind::Socks5, "Basic dTpw", "", ""),
        (ProxyKind::Socks5, "Basic dTpw", "u", "p"),
        (ProxyKind::Socks5, "", "u", ""),
        (ProxyKind::Socks5, "", "", "p"),
        (ProxyKind::Socks5, "", long.as_str(), "p"),
        (ProxyKind::Socks5, "", "u", long.as_str()),
    ] {
        bad.push(Request {
            proxy_kind: kind,
            proxy_user: user.to_string(),
            proxy_password: password.to_string(),
            ..proxied("localhost", auth)
        });
    }
    // a ':' makes it an IPv6 address, which SOCKS has to send as 16 bytes
    for host in [
        "server:invalid",
        "host:80",
        ":::",
        "1::2::3",
        "1:2:3:4:5:6:7",
        "1:2:3:4:5:6:7:8:9",
        "12345::",
        "::ffff:1.2.3.256",
    ] {
        bad.push(Request {
            proxy_kind: ProxyKind::Socks5,
            host: host.to_string(),
            ..proxied("localhost", "")
        });
    }
    for request in &bad {
        let reply = run(request);
        assert_eq!(
            (reply.error, reply.sent, reply.status),
            (Failure::BadRequest, 0, 0),
            "{request:?}"
        );
    }
    for timeout in [0, -1, 86_400_001] {
        let reply = fetch(&new_cancel(-1), &get(port), timeout);
        assert_eq!((reply.error, reply.sent), (Failure::BadRequest, 0));
    }
    // cancelled before the call
    let reply = fetch(&new_cancel(0), &get(port), 20_000);
    assert_eq!((reply.error, reply.sent), (Failure::Cancelled, 0));
    assert!(listener.accept().is_err(), "a connection was made");
    drop(listener);
    // nothing listens there now
    let reply = run(&get(port));
    assert_eq!((reply.error, reply.sent), (Failure::Net, 0));
    assert!(reply.net != 0);
}

fn refused(reply: &[u8], want: Failure) {
    let (port, server) = answer(reply);
    let got = run(&get(port));
    assert_eq!(got.error, want, "{:?}", String::from_utf8_lossy(reply));
    server.join().unwrap();
}

fn bad_replies() {
    use Failure::{BadResponse, TooLarge, Truncated};
    let start = "HTTP/1.1 200 OK\r\n";
    for rest in [
        "content-length: 3\r\ntransfer-encoding: chunked\r\n\r\n0\r\n\r\n",
        "content-length: 3\r\ncontent-length: 4\r\n\r\nabcd",
        "content-length: +3\r\n\r\nabc",
        "content-length : 3\r\n\r\nabc",
        "x: 1\r\n folded\r\n\r\n",
        "x: 1\n\n",
        "transfer-encoding: chunked, gzip\r\n\r\n0\r\n\r\n",
        "transfer-encoding: chunked\r\n\r\nzz\r\nab\r\n0\r\n\r\n",
        "transfer-encoding: chunked\r\n\r\n2\r\nabc\r\n0\r\n\r\n",
        "transfer-encoding: chunked\r\n\r\n2\nab\r\n0\r\n\r\n",
    ] {
        refused(format!("{start}{rest}").as_bytes(), BadResponse);
    }
    refused(b"HTTP/2.0 200 OK\r\n\r\n", BadResponse);
    refused(b"garbage\r\n\r\n", BadResponse);
    refused(b"HTTP/1.1 101 Switching Protocols\r\n\r\n", BadResponse);
    let long = format!("{start}x: {}\r\n\r\n", "a".repeat(20_000));
    refused(long.as_bytes(), BadResponse);

    for cut in [
        &b""[..],
        b"HTTP/1.1 200",
        b"HTTP/1.1 200 OK\r\ncontent-len",
        b"HTTP/1.1 100 Continue\r\n\r\n",
        b"HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\nabc",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nab",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n0\r\n",
    ] {
        refused(cut, Truncated);
    }

    // over the caller's limit, by each framing
    for reply in [
        sized("200 OK", "", &pattern(2000)),
        chunked(&pattern(2000), 100),
        chunked(&pattern(2000), 2000),
        close_delimited(&pattern(2000)),
    ] {
        let (port, server) = answer(&reply);
        let got = run(&Request {
            max_body: 1000,
            ..get(port)
        });
        assert_eq!(got.error, TooLarge);
        assert!(got.body.len() <= 1000);
        server.join().unwrap();
    }
    // a length over the limit is refused from the head: no body follows here
    let (port, server) = answer(b"HTTP/1.1 200 OK\r\ncontent-length: 2000\r\n\r\n");
    let got = run(&Request {
        max_body: 1000,
        ..get(port)
    });
    assert_eq!(got.error, TooLarge);
    server.join().unwrap();
    let (port, server) = answer(&sized("200 OK", "", &pattern(1000)));
    ok(
        &run(&Request {
            max_body: 1000,
            ..get(port)
        }),
        200,
        &pattern(1000),
    );
    server.join().unwrap();
}

fn coded(encoding: &str, body: &[u8], max_body: i64, piece: usize) -> Reply {
    let reply = sized("200 OK", &format!("content-encoding: {encoding}\r\n"), body);
    let (port, server) = origin(None, pieces(&reply, piece), true);
    let got = run(&Request {
        max_body,
        ..get(port)
    });
    server.join().unwrap();
    got
}

fn encodings() {
    let plain = pattern(1 << 20);
    let file = |name: &str| std::fs::read(name).unwrap();
    let (gzip, zlib, raw, br) = (
        file("pattern.gz"),
        file("pattern.zlib"),
        file("pattern.raw"),
        file("pattern.br"),
    );
    for (name, body, code) in [
        ("gzip", &gzip, 1),
        ("x-gzip", &gzip, 1),
        ("GZip", &gzip, 1),
        ("deflate", &zlib, 2),
        ("deflate", &raw, 2),
        ("br", &br, 3),
    ] {
        // whole, and in small pieces
        for piece in [1 << 20, 7] {
            let got = coded(name, body, 2 << 20, piece);
            ok(&got, 200, &plain);
            assert_eq!(got.encoding, code, "{name}");
        }
        // the limit is on what comes out
        let got = coded(name, body, plain.len() as i64, 1 << 20);
        ok(&got, 200, &plain);
        let got = coded(name, body, plain.len() as i64 - 1, 1 << 20);
        assert_eq!(got.error, Failure::TooLarge, "{name}");
        assert!(got.body.len() < plain.len());
        let got = coded(name, body, 1000, 1 << 20);
        assert_eq!(got.error, Failure::TooLarge, "{name}");
        assert!(got.body.len() <= 1000);
        // a stream that stops half way
        let got = coded(name, &body[..body.len() / 2], 2 << 20, 1 << 20);
        assert_eq!(got.error, Failure::Encoding, "{name}");
        let got = coded(
            name,
            b"not compressed at all, whatever it says",
            2 << 20,
            64,
        );
        assert_eq!(got.error, Failure::Encoding, "{name}");
    }
    // two gzip members are one body
    let two = [gzip.clone(), gzip.clone()].concat();
    let twice = [plain.clone(), plain.clone()].concat();
    ok(&coded("gzip", &two, 4 << 20, 13), 200, &twice);
    // over TLS, chunked and coded
    let p = certificates((2000, 2999));
    let mut reply =
        b"HTTP/1.1 200 OK\r\ncontent-encoding: br\r\ntransfer-encoding: chunked\r\n\r\n".to_vec();
    for part in br.chunks(11) {
        reply.extend_from_slice(format!("{:x}\r\n", part.len()).as_bytes());
        reply.extend_from_slice(part);
        reply.extend_from_slice(b"\r\n");
    }
    reply.extend_from_slice(b"0\r\n\r\n");
    let (port, server) = origin(Some(&p), vec![reply], true);
    ok(&run(&get_tls(port, &p)), 200, &plain);
    server.join().unwrap();
    // left as it came: identity, and codings this client does not undo
    for (name, code) in [("identity", 0), ("zstd", -1), ("gzip, br", -1)] {
        let got = coded(name, b"raw bytes", 100, 64);
        ok(&got, 200, b"raw bytes");
        assert_eq!(got.encoding, code, "{name}");
    }
}

/// The request of `keep_coded` for the reply of a server: what came, and what the server was sent.
fn kept_as_sent(reply: Vec<Vec<u8>>, change: impl FnOnce(&mut Request)) -> (Reply, String) {
    let (port, server) = origin(None, reply, true);
    let mut request = Request {
        keep_coded: true,
        ..get(port)
    };
    change(&mut request);
    let got = run(&request);
    let seen = String::from_utf8(server.join().unwrap()).unwrap();
    (got, seen)
}

/// With `keep_coded` the body is the bytes as they came.
fn kept_coded() {
    let file = |name: &str| std::fs::read(name).unwrap();
    for (name, path, code) in [
        ("gzip", "pattern.gz", 1),
        ("deflate", "pattern.zlib", 2),
        ("br", "pattern.br", 3),
        ("zstd", "pattern.gz", -1),
        ("identity", "pattern.gz", 0),
    ] {
        let coded = file(path);
        let reply = sized("200 OK", &format!("content-encoding: {name}\r\n"), &coded);
        for piece in [1 << 20, 7] {
            // the limit is on what came, which is far less than what it decodes to
            let (got, _) = kept_as_sent(pieces(&reply, piece), |r| r.max_body = coded.len() as i64);
            ok(&got, 200, &coded);
            assert_eq!(got.encoding, code, "{name}");
        }
        let (got, _) = kept_as_sent(vec![reply], |r| r.max_body = coded.len() as i64 - 1);
        assert_eq!(got.error, Failure::TooLarge, "{name}");
        assert!(got.body.len() < coded.len());
    }
    // a coded body longer than what it decodes to is bounded by its own length (check.py)
    let flushed = file("flushed.gz");
    let reply = sized("200 OK", "content-encoding: gzip\r\n", &flushed);
    let (got, _) = kept_as_sent(vec![reply.clone()], |r| r.max_body = 20_000);
    assert_eq!(got.error, Failure::TooLarge);
    let (got, _) = kept_as_sent(vec![reply], |r| r.max_body = flushed.len() as i64);
    ok(&got, 200, &flushed);
    // a length over the limit is refused from the head alone, without the room a decoded body is given
    let head = b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\ncontent-length: 2000\r\n\r\n";
    let (got, _) = kept_as_sent(vec![head.to_vec()], |r| r.max_body = 1000);
    assert_eq!(got.error, Failure::TooLarge);
    // bytes that do not decode, and half a stream
    for body in [&b"not compressed at all, whatever it says"[..], &file("pattern.gz")[..100]] {
        let reply = sized("200 OK", "content-encoding: gzip\r\n", body);
        let (got, _) = kept_as_sent(vec![reply], |_| {});
        ok(&got, 200, body);
    }
    // the transfer framing is still removed
    let coded = file("pattern.gz");
    let chunks = gzip_chunked(&coded, 100);
    let (got, seen) = kept_as_sent(pieces(&chunks, 77), |_| {});
    ok(&got, 200, &coded);
    assert_eq!(got.encoding, 1);
    // identity is asked for, unless the caller says what it accepts
    assert!(seen.contains("\r\naccept-encoding: identity\r\nconnection: close\r\n"));
    assert_eq!(seen.matches("accept-encoding").count(), 1);
    let (got, seen) = kept_as_sent(vec![chunks], |r| {
        r.headers = vec![Header {
            name: "Accept-Encoding".to_string(),
            value: "gzip".to_string(),
        }]
    });
    ok(&got, 200, &coded);
    assert!(seen.contains("\r\nAccept-Encoding: gzip\r\n"));
    assert!(!seen.contains("identity"));

    // a download of a coded file resumed: the range is over the coded bytes
    let size = coded.len();
    let cut = size / 3;
    let head = format!("HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\ncontent-length: {size}\r\n\r\n");
    let (first, _) = kept_as_sent(vec![[head.as_bytes(), &coded[..cut]].concat()], |_| {});
    assert_eq!(first.error, Failure::Truncated);
    assert!(first.body == coded[..cut]);
    for name in ["gzip", "zstd"] {
        let extra = format!(
            "content-encoding: {name}\r\ncontent-range: bytes {cut}-{}/{size}\r\n",
            size - 1
        );
        let reply = sized("206 Partial Content", &extra, &coded[cut..]);
        let (rest, seen) = kept_as_sent(vec![reply], |r| r.range_from = cut as i64);
        ok(&rest, 206, &coded[cut..]);
        assert_eq!((rest.range_lo, rest.range_hi), (cut as i64, size as i64));
        assert!(seen.contains("\r\naccept-encoding: identity\r\n"));
        assert!([&first.body[..], &rest.body].concat() == coded);
    }
    // the part is still the one asked for
    let reply = sized(
        "206 Partial Content",
        "content-encoding: gzip\r\ncontent-range: bytes 2-4/10\r\n",
        b"ab",
    );
    let (got, _) = kept_as_sent(vec![reply], |r| r.range_from = 2);
    assert_eq!(got.error, Failure::BadResponse);
}

/// A few bytes that decode to 64 MiB: the cancel flag is still looked at, once for each 64 KiB or so written,
/// also when no single gzip member or chunk is that large.
fn bombs() {
    let members = std::fs::read("members.gz").unwrap();
    // one member in each chunk
    let chunks = gzip_chunked(&members, members.len() / 2048);
    let whole = |name: &str, file: &str| {
        let body = std::fs::read(file).unwrap();
        sized("200 OK", &format!("content-encoding: {name}\r\n"), &body)
    };
    for (name, reply) in [
        ("br", whole("br", "zeros.br")),
        ("gzip", whole("gzip", "zeros.gz")),
        ("members", whole("gzip", "members.gz")),
        ("chunks", chunks),
    ] {
        let request = |port| Request {
            max_body: 128 << 20,
            ..get(port)
        };
        let (port, server) = answer(&reply);
        let got = run(&request(port));
        assert_eq!((got.error, got.body.len()), (Failure::No, 64 << 20));
        server.join().unwrap();
        let (port, server) = answer(&reply);
        let got = fetch(&new_cancel(100), &request(port), 20_000);
        assert_eq!(got.error, Failure::Cancelled, "{name}");
        assert!(got.body.len() <= 100 << 17, "{name} {}", got.body.len());
        server.join().unwrap();
    }
}

fn ranges() {
    let full = pattern(100_000);
    // the first try is cut short and the second takes the rest
    let mut cut = b"HTTP/1.1 200 OK\r\ncontent-length: 100000\r\n\r\n".to_vec();
    cut.extend_from_slice(&full[..40_000]);
    let (port, server) = answer(&cut);
    let first = run(&get(port));
    assert_eq!(first.error, Failure::Truncated);
    assert!(first.body == full[..40_000]);
    server.join().unwrap();

    let (port, server) = answer(&sized(
        "206 Partial Content",
        "content-range: bytes 40000-99999/100000\r\n",
        &full[40_000..],
    ));
    let rest = run(&Request {
        range_from: 40_000,
        ..get(port)
    });
    ok(&rest, 206, &full[40_000..]);
    assert_eq!(
        (rest.range_lo, rest.range_hi, rest.range_size),
        (40_000, 100_000, 100_000)
    );
    let seen = String::from_utf8(server.join().unwrap()).unwrap();
    assert!(seen.contains("\r\naccept-encoding: identity\r\nrange: bytes=40000-\r\n"));
    assert!([first.body, rest.body].concat() == full);

    let ranged = |status: &str, extra: &str, body: &[u8], from: i64| {
        let (port, server) = answer(&sized(status, extra, body));
        let got = run(&Request {
            range_from: from,
            ..get(port)
        });
        server.join().unwrap();
        got
    };
    let range = "content-range: bytes 2-4/10\r\n";
    for (extra, body, from, want) in [
        (range, &b"abc"[..], 3, Failure::BadRange),
        (range, b"abc", -1, Failure::BadRange),
        ("", b"abc", 2, Failure::BadRange),
        (
            "content-range: bytes 2-x/10\r\n",
            b"abc",
            2,
            Failure::BadRange,
        ),
        (
            "content-range: bytes */10\r\n",
            b"abc",
            2,
            Failure::BadRange,
        ),
        (range, b"ab", 2, Failure::BadResponse),
        (range, b"abcd", 2, Failure::BadResponse),
    ] {
        let got = ranged("206 Partial Content", extra, body, from);
        assert_eq!(got.error, want, "{extra} {from}");
    }
    // a part that ends with the connection, cut short
    let (port, server) =
        answer(b"HTTP/1.1 206 Partial Content\r\ncontent-range: bytes 2-4/10\r\n\r\nab");
    let got = run(&Request {
        range_from: 2,
        ..get(port)
    });
    assert_eq!(got.error, Failure::Truncated);
    server.join().unwrap();
    let got = ranged(
        "206 Partial Content",
        "content-range: bytes 2-4/10\r\ncontent-encoding: gzip\r\n",
        b"abc",
        2,
    );
    assert_eq!(got.error, Failure::Encoding);
    let got = ranged(
        "416 Range Not Satisfiable",
        "content-range: bytes */10\r\n",
        b"",
        20,
    );
    ok(&got, 416, b"");
    assert_eq!(got.range_size, 10);
}

fn certificates_checked() {
    let p = certificates((2000, 2999));
    let reply = vec![sized("200 OK", "", b"secret")];
    let rejected = |p: &Pki, host: &str, ca: &[u8], code: i64| {
        let (port, server) = origin(Some(p), reply.clone(), true);
        let got = run(&Request {
            secure: true,
            host: host.to_string(),
            extra_ca: ca.to_vec(),
            ..get(port)
        });
        assert_eq!(
            (got.error, got.tls, got.sent, got.status),
            (Failure::Tls, code, 0, 0)
        );
        assert!(server.join().unwrap().is_empty());
    };
    rejected(&p, HOST, &[], 3);
    rejected(&p, HOST, &certificates((2000, 2999)).ca, 3);
    rejected(&p, "localhost", &p.ca, 4);
    let old = certificates((2000, 2001));
    rejected(&old, HOST, &old.ca, 5);
    let got = run(&Request {
        secure: true,
        extra_ca: b"no certificate".to_vec(),
        ..get(1)
    });
    assert_eq!((got.error, got.tls, got.sent), (Failure::Tls, 2, 0));

    // a body that ends with the connection needs close_notify
    let (port, server) = origin(Some(&p), vec![close_delimited(b"half")], false);
    let got = run(&get_tls(port, &p));
    assert_eq!(got.error, Failure::Truncated);
    server.join().unwrap();
    // one with its own length does not
    let (port, server) = origin(Some(&p), vec![sized("200 OK", "", b"whole")], false);
    ok(&run(&get_tls(port, &p)), 200, b"whole");
    server.join().unwrap();
}

/// A proxy for one CONNECT: answers with `answer`, then is the origin itself on the same connection.
fn proxy(
    answer: &'static [u8],
    tls: Option<&Pki>,
    reply: Vec<u8>,
) -> (i64, JoinHandle<(Vec<u8>, Vec<u8>)>) {
    let (listener, port) = listen();
    let tls = tls.map(|p| p.server.clone());
    let thread = thread::spawn(move || {
        let mut sock = accept(&listener);
        let connect = read_request(&mut sock);
        sock.write_all(answer).unwrap();
        if !String::from_utf8_lossy(answer).contains("HTTP/1.1 200") {
            sock.finish(true);
            drain(&mut sock);
            return (connect, Vec::new());
        }
        let mut wire: Box<dyn Wire> = match tls {
            None => Box::new(sock),
            Some(config) => Box::new(StreamOwned::new(
                ServerConnection::new(config).unwrap(),
                sock,
            )),
        };
        let request = read_request(&mut *wire);
        if !request.is_empty() {
            let _ = wire.write_all(&reply);
        }
        wire.finish(true);
        drain(&mut *wire);
        (connect, request)
    });
    (port, thread)
}

fn proxies() {
    const OPEN: &[u8] = b"HTTP/1.1 200 Connection established\r\n\r\n";
    let via = |port: i64, request: Request| Request {
        proxy_host: "127.0.0.1".to_string(),
        proxy_port: port,
        ..request
    };
    // the name is resolved by the proxy, never here
    let target = |secure: bool| Request {
        secure,
        host: "server.invalid".to_string(),
        ..get(8080)
    };
    let (port, server) = proxy(OPEN, None, sized("200 OK", "", b"through"));
    ok(&run(&via(port, target(false))), 200, b"through");
    let (connect, request) = server.join().unwrap();
    assert_eq!(
        String::from_utf8(connect).unwrap(),
        "CONNECT server.invalid:8080 HTTP/1.1\r\nhost: server.invalid:8080\r\n\r\n"
    );
    assert!(request.starts_with(b"GET /file?x=1 HTTP/1.1\r\nhost: server.invalid:8080\r\n"));

    // an interim reply of the proxy is skipped
    let (port, server) = proxy(
        b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n\r\n",
        None,
        sized("200 OK", "", b"later"),
    );
    ok(&run(&via(port, target(false))), 200, b"later");
    server.join().unwrap();

    // TLS goes through the tunnel, checked against the origin's name
    let p = certificates((2000, 2999));
    let (port, server) = proxy(OPEN, Some(&p), sized("200 OK", "", b"sealed"));
    let got = run(&via(
        port,
        Request {
            proxy_auth: "Basic dTpw".to_string(),
            ..get_tls(443, &p)
        },
    ));
    ok(&got, 200, b"sealed");
    let (connect, request) = server.join().unwrap();
    assert_eq!(
        String::from_utf8(connect).unwrap(),
        format!(
            "CONNECT {HOST}:443 HTTP/1.1\r\nhost: {HOST}:443\r\n\
             proxy-authorization: Basic dTpw\r\n\r\n"
        )
    );
    // the default port is left out of Host, and the proxy's password does not reach the origin
    let want = format!("GET /file?x=1 HTTP/1.1\r\nhost: {HOST}\r\n");
    assert!(request.starts_with(want.as_bytes()));
    assert!(!String::from_utf8_lossy(&request).contains("proxy-auth"));

    // an IPv6 address is bracketed
    let (port, server) = proxy(OPEN, None, sized("200 OK", "", b"six"));
    let got = run(&via(
        port,
        Request {
            host: "::1".to_string(),
            ..get(80)
        },
    ));
    ok(&got, 200, b"six");
    let (connect, request) = server.join().unwrap();
    assert!(connect.starts_with(b"CONNECT [::1]:80 HTTP/1.1\r\n"));
    assert!(request.starts_with(b"GET /file?x=1 HTTP/1.1\r\nhost: [::1]\r\n"));

    for (answer, status) in [
        (
            &b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n"[..],
            407,
        ),
        (b"HTTP/1.1 502 Bad Gateway\r\n\r\n", 502),
        (b"HTTP/1.1 302 Found\r\nlocation: /\r\n\r\n", 302),
        // bytes before the tunnel is used
        (b"HTTP/1.1 200 OK\r\n\r\nHTTP/1.1 200 OK\r\n\r\n", 0),
        (b"nonsense\r\n\r\n", 0),
        (b"HTTP/1.1 20", 0),
    ] {
        // the same from an https proxy, inside its TLS
        for secure_proxy in [false, true] {
            let (listener, port) = listen();
            let front = secure_proxy.then(|| p.server.clone());
            let server = thread::spawn(move || {
                let mut sock = over(Box::new(accept(&listener)), front);
                read_request(&mut *sock);
                sock.write_all(answer).unwrap();
                sock.finish(true);
                let mut rest = Vec::new();
                let _ = sock.read_to_end(&mut rest);
                rest
            });
            let mut request = via(port, target(false));
            if secure_proxy {
                request.proxy_kind = ProxyKind::Https;
                request.extra_ca = p.ca.clone();
            }
            let got = run(&request);
            assert_eq!(
                (got.error, got.tls, got.status),
                (Failure::Proxy, 0, status),
                "{secure_proxy} {:?}",
                String::from_utf8_lossy(answer)
            );
            // nothing of the request went to a proxy that did not open the tunnel
            assert!(server.join().unwrap().is_empty());
        }
    }

    // without a proxy host the kind and the credentials mean nothing
    let (port, server) = answer(&sized("200 OK", "", b"direct"));
    let request = Request {
        proxy_kind: ProxyKind::Socks5,
        proxy_user: USER.to_string(),
        ..get(port)
    };
    ok(&run(&request), 200, b"direct");
    no_credentials(&server.join().unwrap());

    tunnels();
    socks_replies();
}

/// The proxy kinds, as a value that can be copied and printed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Via {
    Http,
    Https,
    Socks,
}

impl Via {
    fn kind(self) -> ProxyKind {
        match self {
            Via::Http => ProxyKind::Http,
            Via::Https => ProxyKind::Https,
            Via::Socks => ProxyKind::Socks5,
        }
    }
}

// what only the proxy may see
const BASIC: &str = "Basic c2VjcmV0";
const USER: &str = "proxy-user";
const PASSWORD: &str = "proxy-pass";

/// A SOCKS reply to a CONNECT that was done.
const BOUND: &[u8] = &[5, 0, 0, 1, 127, 0, 0, 1, 0x1f, 0x90];

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|w| w == text.as_bytes())
}

fn no_credentials(request: &[u8]) {
    for secret in [BASIC, USER, PASSWORD, "proxy-"] {
        assert!(!contains(request, secret), "{secret} reached the origin");
    }
}

/// `request` through the proxy of this kind at `port`, with the credentials that kind takes.
fn through(via: Via, port: i64, request: Request) -> Request {
    let (auth, user, password) = match via {
        Via::Http | Via::Https => (BASIC, "", ""),
        Via::Socks => ("", USER, PASSWORD),
    };
    Request {
        proxy_kind: via.kind(),
        proxy_host: HOST.to_string(),
        proxy_port: port,
        proxy_auth: auth.to_string(),
        proxy_user: user.to_string(),
        proxy_password: password.to_string(),
        ..request
    }
}

/// Appends the next `n` bytes of the client to `got`; false if it went away.
fn more(wire: &mut dyn Wire, got: &mut Vec<u8>, n: usize) -> bool {
    let at = got.len();
    got.resize(at + n, 0);
    let read = wire.read_exact(&mut got[at..]).is_ok();
    if !read {
        got.truncate(at);
    }
    read
}

fn read_greeting(wire: &mut dyn Wire) -> Vec<u8> {
    let mut got = Vec::new();
    if more(wire, &mut got, 2) {
        let methods = usize::from(got[1]);
        more(wire, &mut got, methods);
    }
    got
}

/// The user and password message of RFC 1929.
fn read_auth(wire: &mut dyn Wire) -> Vec<u8> {
    let mut got = Vec::new();
    if more(wire, &mut got, 2) {
        let user = usize::from(got[1]);
        if more(wire, &mut got, user + 1) {
            let password = usize::from(got[got.len() - 1]);
            more(wire, &mut got, password);
        }
    }
    got
}

fn read_connect(wire: &mut dyn Wire) -> Vec<u8> {
    let mut got = Vec::new();
    if more(wire, &mut got, 4) {
        let atyp = got[3];
        let address = match atyp {
            1 => 4,
            4 => 16,
            3 if more(wire, &mut got, 1) => usize::from(got[4]),
            _ => return got,
        };
        more(wire, &mut got, address + 2);
    }
    got
}

/// Writes `bytes`, one at a time and apart if `split`.
fn say(wire: &mut dyn Wire, bytes: &[u8], split: bool) {
    let size = if split { 1 } else { bytes.len().max(1) };
    for piece in bytes.chunks(size) {
        let _ = wire.write_all(piece).and_then(|()| wire.flush());
        if split {
            thread::sleep(Duration::from_millis(2));
        }
    }
}

/// The part of a proxy of this kind that accepts: reads what opens the tunnel and answers it. Returns the
/// client's messages, the last one empty if it went away.
fn open_tunnel(via: Via, wire: &mut dyn Wire) -> Vec<Vec<u8>> {
    if via != Via::Socks {
        let connect = read_request(wire);
        if !connect.is_empty() {
            say(wire, b"HTTP/1.1 200 Connection established\r\n\r\n", false);
        }
        return vec![connect];
    }
    let greeting = read_greeting(wire);
    let mut said = vec![greeting.clone()];
    if greeting.is_empty() {
        return said;
    }
    // user and password if the client offers them
    let method = if greeting.len() > 3 { 2 } else { 0 };
    say(wire, &[5, method], false);
    if method == 2 {
        said.push(read_auth(wire));
        if said[1].is_empty() {
            return said;
        }
        say(wire, &[1, 0], false);
    }
    let connect = read_connect(wire);
    if !connect.is_empty() {
        say(wire, BOUND, false);
    }
    said.push(connect);
    said
}

/// A proxy of this kind for one tunnel (`front` is the certificate of an https one) that is itself the origin
/// behind the tunnel, over TLS with `tls`. The thread returns the proxy's messages and the origin's request.
fn tunnel_proxy(
    via: Via,
    front: &Pki,
    tls: Option<&Pki>,
    reply: Vec<u8>,
    clean: bool,
) -> (i64, JoinHandle<(Vec<Vec<u8>>, Vec<u8>)>) {
    let (listener, port) = listen();
    let front = (via == Via::Https).then(|| front.server.clone());
    let tls = tls.map(|p| p.server.clone());
    let thread = thread::spawn(move || {
        let mut wire = over(Box::new(accept(&listener)), front);
        let said = open_tunnel(via, &mut *wire);
        let mut request = Vec::new();
        if said.iter().all(|m| !m.is_empty()) {
            wire = over(wire, tls);
            request = read_request(&mut *wire);
            if !request.is_empty() {
                let _ = wire.write_all(&reply).and_then(|()| wire.flush());
            }
        }
        wire.finish(clean);
        drain(&mut *wire);
        (said, request)
    });
    (port, thread)
}

/// Every kind of proxy to an http and an https origin. Proxy and origin have certificates of different names
/// from different CAs, so a check against the wrong one of either fails.
fn tunnels() {
    let front = certificates((2000, 2999));
    let far = pki_named("server.invalid", (2000, 2999), rustls::DEFAULT_VERSIONS);
    let cas = [&front.ca[..], &far.ca[..]].concat();
    let target = |secure: bool| Request {
        secure,
        host: "server.invalid".to_string(),
        extra_ca: cas.clone(),
        ..get(8080)
    };
    for via in [Via::Http, Via::Https, Via::Socks] {
        for secure in [false, true] {
            let tls = secure.then_some(&far);
            let (port, server) =
                tunnel_proxy(via, &front, tls, sized("200 OK", "", b"through"), true);
            ok(&run(&through(via, port, target(secure))), 200, b"through");
            let (said, request) = server.join().unwrap();
            let want = match via {
                Via::Http | Via::Https => vec![format!(
                    "CONNECT server.invalid:8080 HTTP/1.1\r\nhost: server.invalid:8080\r\n\
                     proxy-authorization: {BASIC}\r\n\r\n"
                )
                .into_bytes()],
                Via::Socks => vec![
                    vec![5, 2, 2, 0],
                    [
                        &[1, USER.len() as u8][..],
                        USER.as_bytes(),
                        &[PASSWORD.len() as u8],
                        PASSWORD.as_bytes(),
                    ]
                    .concat(),
                    [&[5, 1, 0, 3, 14][..], b"server.invalid", &[0x1f, 0x90]].concat(),
                ],
            };
            assert_eq!(said, want, "{via:?} {secure}");
            assert!(request.starts_with(b"GET /file?x=1 HTTP/1.1\r\nhost: server.invalid:8080\r\n"));
            no_credentials(&request);

            // far more than one TLS record or buffer, both ways
            let body = pattern(1 << 20);
            let (port, server) = tunnel_proxy(via, &front, tls, sized("200 OK", "", &body), true);
            let upload = Request {
                method: "POST".to_string(),
                body: body.clone(),
                ..target(secure)
            };
            ok(&run(&through(via, port, upload)), 200, &body);
            let (_, request) = server.join().unwrap();
            assert!(request.starts_with(b"POST /file?x=1 HTTP/1.1\r\n"));
            assert!(
                request.ends_with(&body),
                "{via:?} {secure}: the upload differs"
            );
            no_credentials(&request);

            // a reply that ends with the connection: over TLS, of the origin or of the proxy, only
            // close_notify says that it is whole
            for clean in [true, false] {
                let (port, server) =
                    tunnel_proxy(via, &front, tls, close_delimited(b"half"), clean);
                let got = run(&through(via, port, target(secure)));
                if clean || (!secure && via != Via::Https) {
                    ok(&got, 200, b"half");
                } else {
                    assert_eq!(got.error, Failure::Truncated, "{via:?} {secure}");
                }
                server.join().unwrap();
            }
        }

        // the origin's certificate is checked against the origin's name: the proxy's one does not pass
        for (cert, ca, code) in [(&front, &cas, 4), (&far, &front.ca, 3)] {
            let (port, server) = tunnel_proxy(
                via,
                &front,
                Some(cert),
                sized("200 OK", "", b"secret"),
                true,
            );
            let request = Request {
                extra_ca: ca.clone(),
                ..target(true)
            };
            let got = run(&through(via, port, request));
            assert_eq!(
                (got.error, got.tls, got.status),
                (Failure::Tls, code, 0),
                "{via:?}"
            );
            assert!(server.join().unwrap().1.is_empty());
        }
    }

    // the certificate of an https proxy is checked against the proxy's name: the origin's one does not pass
    for (cert, ca, code) in [(&far, &cas, 4), (&front, &far.ca, 3)] {
        for secure in [false, true] {
            let tls = secure.then_some(&far);
            let reply = sized("200 OK", "", b"secret");
            let (port, server) = tunnel_proxy(Via::Https, cert, tls, reply, true);
            let request = Request {
                extra_ca: ca.clone(),
                ..target(secure)
            };
            let got = run(&through(Via::Https, port, request));
            assert_eq!(
                (got.error, got.tls, got.status),
                (Failure::Proxy, code, 0),
                "{secure}"
            );
            // neither CONNECT nor the credentials
            let (said, request) = server.join().unwrap();
            assert!(said.concat().is_empty() && request.is_empty());
        }
    }
    let (listener, port) = listen();
    let request = Request {
        extra_ca: b"no certificate".to_vec(),
        ..target(false)
    };
    let got = run(&through(Via::Https, port, request));
    assert_eq!((got.error, got.tls, got.status), (Failure::Proxy, 2, 0));
    drop(listener);

    // a fault of the proxy's TLS after the request went out is not a Proxy failure: it may have arrived
    let (listener, port) = listen();
    let config = front.server.clone();
    let server = thread::spawn(move || {
        let mut wire = StreamOwned::new(ServerConnection::new(config).unwrap(), accept(&listener));
        open_tunnel(Via::Https, &mut wire);
        let request = read_request(&mut wire);
        // a record that no key made
        let mut record = vec![23, 3, 3, 0, 32];
        record.extend_from_slice(&[0; 32]);
        wire.sock.write_all(&record).unwrap();
        drain(&mut wire.sock);
        request
    });
    let request = Request {
        method: "POST".to_string(),
        body: b"once".to_vec(),
        ..target(false)
    };
    let got = run(&through(Via::Https, port, request));
    assert_eq!((got.error, got.tls), (Failure::Tls, 7));
    let request = server.join().unwrap();
    assert!(request.ends_with(b"once"));
    assert_eq!(got.sent, request.len() as i64);

    // SOCKS takes an address as its bytes and leaves a name to the proxy
    for (host, to, address) in [
        ("192.0.2.7", 80u16, vec![1, 192, 0, 2, 7]),
        (
            "::1",
            80,
            vec![4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        ),
        (
            "2001:db8::2:1",
            443,
            vec![4, 0x20, 1, 0xd, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1],
        ),
        (
            "::ffff:192.0.2.1",
            80,
            vec![4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 192, 0, 2, 1],
        ),
        // not an IPv4 address, so a name
        ("192.0.2.256", 80, [&[3, 11][..], b"192.0.2.256"].concat()),
    ] {
        let (port, server) =
            tunnel_proxy(Via::Socks, &front, None, sized("200 OK", "", b"ok"), true);
        let request = Request {
            proxy_kind: ProxyKind::Socks5,
            proxy_host: HOST.to_string(),
            proxy_port: port,
            host: host.to_string(),
            ..get(i64::from(to))
        };
        ok(&run(&request), 200, b"ok");
        let (said, _) = server.join().unwrap();
        let connect = [&[5, 1, 0][..], &address, &to.to_be_bytes()].concat();
        assert_eq!(said, [vec![5, 1, 0], connect], "{host}");
    }

    // the longest user and password
    let long = "u".repeat(255);
    let (port, server) = tunnel_proxy(Via::Socks, &front, None, sized("200 OK", "", b"ok"), true);
    let request = Request {
        proxy_user: long.clone(),
        proxy_password: long.clone(),
        ..through(Via::Socks, port, target(false))
    };
    ok(&run(&request), 200, b"ok");
    let (said, _) = server.join().unwrap();
    let auth = [&[1, 255][..], long.as_bytes(), &[255], long.as_bytes()].concat();
    assert_eq!(said[1], auth);
}

/// A SOCKS proxy that answers the client's messages with `replies`, one each. Without `behind` it then ends;
/// with it, it answers the request that comes through the tunnel. The thread returns the messages and what came
/// after the last reply.
fn socks(
    replies: Vec<Vec<u8>>,
    split: bool,
    behind: Option<Vec<u8>>,
) -> (i64, JoinHandle<(Vec<Vec<u8>>, Vec<u8>)>) {
    let (listener, port) = listen();
    let thread = thread::spawn(move || {
        let mut sock = accept(&listener);
        sock.set_nodelay(true).unwrap();
        let mut said = Vec::new();
        for (step, reply) in replies.iter().enumerate() {
            said.push(match step {
                0 => read_greeting(&mut sock),
                1 if replies[0] == [5, 2] => read_auth(&mut sock),
                _ => read_connect(&mut sock),
            });
            say(&mut sock, reply, split);
        }
        let after = match behind {
            None => {
                sock.finish(true);
                let mut rest = Vec::new();
                let _ = sock.read_to_end(&mut rest);
                rest
            }
            Some(answer) => {
                let request = read_request(&mut sock);
                if !request.is_empty() {
                    let _ = sock.write_all(&answer);
                }
                sock.finish(true);
                drain(&mut sock);
                request
            }
        };
        (said, after)
    });
    (port, thread)
}

fn socks_replies() {
    let target = |creds: bool, port: i64| {
        let mut request = through(
            Via::Socks,
            port,
            Request {
                host: "server.invalid".to_string(),
                ..get(8080)
            },
        );
        if !creds {
            request.proxy_user.clear();
            request.proxy_password.clear();
        }
        request
    };
    // whether the client has credentials, the replies (the last is the bad one) and the status
    let mut cases: Vec<(bool, Vec<Vec<u8>>, i64)> = Vec::new();
    // to the greeting
    for (creds, reply, status) in [
        (false, vec![5, 0xff], 407),
        (true, vec![5, 0xff], 407),
        (false, vec![], 0),
        (false, vec![5], 0),
        (false, vec![4, 0], 0),
        // methods that were not offered
        (false, vec![5, 2], 0),
        (false, vec![5, 1], 0),
        (true, vec![5, 1], 0),
        // bytes after the reply
        (false, vec![5, 0, 0], 0),
        (true, vec![5, 2, 0], 0),
        (false, b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec(), 0),
    ] {
        cases.push((creds, vec![reply], status));
    }
    // to the user and password
    for (reply, status) in [
        (vec![1, 1], 407),
        (vec![1, 0xff], 407),
        (vec![], 0),
        (vec![1], 0),
        (vec![5, 0], 0),
        (vec![1, 0, 0], 0),
    ] {
        cases.push((true, vec![vec![5, 2], reply], status));
    }
    // to the CONNECT
    let rep = |code: u8| {
        let mut reply = BOUND.to_vec();
        reply[1] = code;
        reply
    };
    for (reply, status) in [
        (rep(1), 1),
        (rep(5), 5),
        (rep(8), 8),
        (rep(0xff), 255),
        (vec![], 0),
        (vec![5], 0),
        (vec![5, 0], 0),
        (BOUND[..4].to_vec(), 0),
        (BOUND[..9].to_vec(), 0),
        (vec![5, 0, 0, 3], 0),
        (vec![5, 0, 0, 3, 4, b'a', 0, 80], 0),
        ([&[5, 0, 0, 4][..], &[0u8; 17]].concat(), 0),
        // an address type there is none of, another version
        (vec![5, 0, 0, 2, 0, 0, 0, 0, 0, 0], 0),
        (vec![4, 0, 0, 1, 0, 0, 0, 0, 0, 0], 0),
        (b"HTTP/1.1 200 OK\r\n\r\n".to_vec(), 0),
        // bytes after the reply
        ([BOUND, b"x"].concat(), 0),
        (
            [BOUND, b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n"].concat(),
            0,
        ),
    ] {
        cases.push((false, vec![vec![5, 0], reply.clone()], status));
        cases.push((true, vec![vec![5, 2], vec![1, 0], reply], status));
    }
    for (creds, replies, status) in cases {
        let what = format!("{creds} {replies:?}");
        let steps = replies.len();
        let (port, server) = socks(replies, false, None);
        let got = run(&target(creds, port));
        assert_eq!(
            (got.error, got.tls, got.status),
            (Failure::Proxy, 0, status),
            "{what}"
        );
        // each message was sent and nothing after the reply that ended it
        let (said, rest) = server.join().unwrap();
        assert!(
            said.len() == steps && said.iter().all(|m| !m.is_empty()),
            "{what}"
        );
        assert!(rest.is_empty(), "{what}: {rest:?}");
    }

    // replies with each kind of bound address, whole and byte by byte
    for bound in [
        BOUND.to_vec(),
        [&[5, 0, 0, 3, 5][..], b"bound", &[0, 80]].concat(),
        vec![5, 0, 0, 3, 1, b'a', 0, 80],
        vec![5, 0, 0, 3, 0, 0, 80],
        [&[5, 0, 0, 4][..], &[0u8; 16], &[0, 80]].concat(),
    ] {
        for split in [false, true] {
            for creds in [false, true] {
                let replies = if creds {
                    vec![vec![5, 2], vec![1, 0], bound.clone()]
                } else {
                    vec![vec![5, 0], bound.clone()]
                };
                let (port, server) = socks(replies, split, Some(sized("200 OK", "", b"ok")));
                ok(&run(&target(creds, port)), 200, b"ok");
                let (_, request) = server.join().unwrap();
                assert!(request.starts_with(b"GET /file?x=1 HTTP/1.1\r\n"));
                no_credentials(&request);
            }
        }
    }

    // a proxy that asks for no password although one was offered
    let replies = vec![vec![5, 0], BOUND.to_vec()];
    let (port, server) = socks(replies, false, Some(sized("200 OK", "", b"ok")));
    ok(&run(&target(true, port)), 200, b"ok");
    let (said, request) = server.join().unwrap();
    assert_eq!(said[0], [5, 2, 2, 0]);
    assert!(said[1].starts_with(&[5, 1, 0, 3]));
    no_credentials(&request);
}

/// Where a peer stops answering.
#[derive(Clone, Copy, Debug)]
enum Stall {
    Proxy,
    HttpsProxy,
    SocksProxy,
    Handshake,
    Send,
    Head,
    Body,
    Trickle,
}

/// A peer that goes quiet at `stall` and stays connected until the sender is dropped.
fn stalled(stall: Stall, p: &Pki) -> (Request, mpsc::Sender<()>, JoinHandle<()>) {
    let (listener, port) = listen();
    let (release, held) = mpsc::channel::<()>();
    let thread = thread::spawn(move || {
        // a call that was cancelled early may never connect
        listener.set_nonblocking(true).unwrap();
        let mut sock = loop {
            match listener.accept() {
                Ok((sock, _)) => break sock,
                Err(_) if held.try_recv() == Err(mpsc::TryRecvError::Disconnected) => return,
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
        };
        sock.set_nonblocking(false).unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut buf = [0; 4096];
        match stall {
            Stall::Proxy | Stall::Head => {
                read_request(&mut sock);
            }
            Stall::HttpsProxy | Stall::SocksProxy | Stall::Handshake | Stall::Send => {
                let _ = sock.read(&mut buf);
            }
            Stall::Body => {
                read_request(&mut sock);
                sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n0123456789")
                    .unwrap();
            }
            // never quiet for long: only one deadline for the whole call ends it
            Stall::Trickle => {
                read_request(&mut sock);
                sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n")
                    .unwrap();
                while held.recv_timeout(Duration::from_millis(100))
                    == Err(mpsc::RecvTimeoutError::Timeout)
                {
                    if sock.write_all(b"x").is_err() {
                        break;
                    }
                }
            }
        }
        let _ = held.recv();
    });
    let base = get(port);
    let request = match stall {
        Stall::Proxy => Request {
            proxy_host: "127.0.0.1".to_string(),
            proxy_port: port,
            ..base
        },
        Stall::HttpsProxy => Request {
            proxy_kind: ProxyKind::Https,
            proxy_host: "127.0.0.1".to_string(),
            proxy_port: port,
            extra_ca: p.ca.clone(),
            ..base
        },
        Stall::SocksProxy => Request {
            proxy_kind: ProxyKind::Socks5,
            proxy_host: "127.0.0.1".to_string(),
            proxy_port: port,
            ..base
        },
        Stall::Handshake => get_tls(port, p),
        // far more than the socket buffers hold
        Stall::Send => Request {
            method: "PUT".to_string(),
            body: vec![7; 64 << 20],
            ..base
        },
        Stall::Head | Stall::Body | Stall::Trickle => base,
    };
    (request, release, thread)
}

fn timeouts_and_cancels() {
    let p = certificates((2000, 2999));
    for stall in [
        Stall::Proxy,
        Stall::HttpsProxy,
        Stall::SocksProxy,
        Stall::Handshake,
        Stall::Send,
        Stall::Head,
        Stall::Body,
        Stall::Trickle,
    ] {
        for cancel in [false, true] {
            let (request, release, server) = stalled(stall, &p);
            let stop = new_cancel(-1);
            let setter = cancel.then(|| {
                let flag: Cancel = share_cancel(&stop);
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(300));
                    flag.cancel();
                })
            });
            let started = Instant::now();
            let got = fetch(&stop, &request, if cancel { 30_000 } else { 700 });
            let took = started.elapsed();
            let want = if cancel {
                Failure::Cancelled
            } else {
                Failure::Timeout
            };
            assert_eq!(got.error, want, "{stall:?} {cancel}");
            assert!(took >= Duration::from_millis(250), "{stall:?} {took:?}");
            assert!(took < Duration::from_secs(10), "{stall:?} {took:?}");
            match stall {
                Stall::Proxy | Stall::SocksProxy => assert!(got.sent > 0 && got.status == 0),
                Stall::HttpsProxy => assert_eq!(got.sent, 0),
                Stall::Handshake => assert_eq!(got.sent, 0),
                Stall::Send => assert!(got.sent > 0 && got.sent < 64 << 20),
                Stall::Head => assert!(got.sent > 0 && got.status == 0),
                Stall::Body => assert_eq!((got.status, &got.body[..]), (200, &b"0123456789"[..])),
                Stall::Trickle => assert!(got.status == 200 && got.body.len() < 1000),
            }
            if let Some(setter) = setter {
                setter.join().unwrap();
            }
            drop(release);
            server.join().unwrap();
        }
    }
    // cancel seen between two sends: nothing more is written, at whichever point the flag turns
    for after in 1..12 {
        let (listener, port) = listen();
        let server = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                if let Ok((mut sock, _)) = listener.accept() {
                    sock.set_nonblocking(false).unwrap();
                    let mut got = Vec::new();
                    let _ = sock.read_to_end(&mut got);
                    return got.len();
                }
                thread::sleep(Duration::from_millis(5));
            }
            0
        });
        let got = fetch(
            &new_cancel(after),
            &Request {
                method: "PUT".to_string(),
                body: vec![7; 400_000],
                ..get(port)
            },
            2_000,
        );
        assert_eq!(got.error, Failure::Cancelled, "{after}");
        let arrived = server.join().unwrap();
        // at most one piece of 64 KiB for each look at the flag
        assert!(arrived <= (after as usize) << 16, "{after}: {arrived}");
        assert!(
            arrived as i64 <= got.sent,
            "{after}: {arrived} {}",
            got.sent
        );
    }
}

/// Random bytes and random damage to good replies never panic and never pass the limit.
fn damaged_replies() {
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let bases = [
        sized("200 OK", "", b"hello world"),
        chunked(&pattern(300), 64),
        sized(
            "200 OK",
            "content-encoding: br\r\n",
            &std::fs::read("pattern.br").unwrap(),
        ),
        sized(
            "200 OK",
            "content-encoding: gzip\r\n",
            &std::fs::read("pattern.gz").unwrap(),
        ),
        sized("206 Partial", "content-range: bytes 1-3/9\r\n", b"abc"),
    ];
    for round in 0..600 {
        let mut reply = bases[round % bases.len()].clone();
        for _ in 0..=next(4) {
            let at = next(
                reply
                    .len()
                    .min(if round % 2 == 0 { 120 } else { reply.len() }),
            );
            match next(3) {
                0 => reply[at] = next(256) as u8,
                1 => reply.truncate(at + 1),
                _ => reply.insert(at, b"\r\n:;0123456789abcdef "[next(20)]),
            }
        }
        let (port, server) = origin(None, pieces(&reply, 1 + next(400)), true);
        let got = run(&Request {
            max_body: 4096,
            range_from: if round % bases.len() == 4 { 1 } else { -1 },
            ..get(port)
        });
        assert!(got.body.len() <= 4096);
        server.join().unwrap();
    }
}

fn main() {
    for (name, test) in [
        ("requests", requests as fn()),
        ("refused requests", refused_requests),
        ("bad replies", bad_replies),
        ("encodings", encodings),
        ("kept coded", kept_coded),
        ("ranges", ranges),
        ("bombs", bombs),
        ("certificates", certificates_checked),
        ("proxy", proxies),
        ("timeouts and cancel", timeouts_and_cancels),
        ("damaged replies", damaged_replies),
        ("streaming", stream_host::tests),
        ("kept connections", conn_host::tests),
    ] {
        println!("{name}");
        test();
    }
    println!("framings");
    framings(None);
    framings(Some(&certificates((2000, 2999))));
    println!("ok");
}
