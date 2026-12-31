//! Connections of pkgs/fetch kept from one request to the next (probe.pruv `session`), against a server that records
//! which connection each request came in on. The path of a request says what the server does with it.
use super::*;
use crate::probe;
use crate::stream_host::failure;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

// the bits of a step
const SECOND: u8 = 1;
const STREAMED: u8 = 2;
const UNREAD: u8 = 4;
const OTHER_STOP: u8 = 8;

/// What the running session has been told, and how long it waits after each reply.
#[derive(Default)]
struct Run {
    replies: Vec<(Failure, i64, Vec<u8>)>,
    pause: Duration,
}

thread_local! {
    static RUN: RefCell<Run> = RefCell::default();
}

pub fn on_reply(error: i64, status: i64, body: &[u8]) {
    let pause = RUN.with_borrow_mut(|run| {
        run.replies.push((failure(error), status, body.to_vec()));
        run.pause
    });
    thread::sleep(pause);
}

/// Every request that came in, with the number of its connection (from 1, in the order accepted).
type Log = Arc<Mutex<Vec<(usize, Vec<u8>)>>>;

struct Server {
    port: i64,
    log: Log,
}

impl Server {
    /// The connection of each request, and the method and path of it.
    fn seen(&self) -> Vec<(usize, String)> {
        let log = self.log.lock().unwrap();
        log.iter()
            .map(|(id, request)| {
                let line = request.split(|&b| b == b'\r').next().unwrap();
                let line = String::from_utf8_lossy(line);
                (*id, line.trim_end_matches(" HTTP/1.1").to_string())
            })
            .collect()
    }

    fn connections(&self) -> Vec<usize> {
        self.seen().iter().map(|s| s.0).collect()
    }
}

/// Answers the `nth` request of a connection; false ends the connection.
fn respond(wire: &mut dyn Wire, request: &[u8], nth: usize) -> bool {
    let text = String::from_utf8_lossy(&request[..request.len().min(200)]).into_owned();
    let mut words = text.split(' ');
    let (method, path) = (words.next().unwrap(), words.next().unwrap());
    let ok = sized("200 OK", "", b"ok");
    let (reply, keep) = match path {
        "/ok" if method == "HEAD" => (
            b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\n".to_vec(),
            true,
        ),
        "/ok" => (ok, true),
        "/chunked" => (chunked(&pattern(70_000), 4000), true),
        "/big" => (sized("200 OK", "", &pattern(1 << 20)), true),
        // 1 MiB under gzip (check.py)
        "/coded" => {
            let coded = std::fs::read("pattern.gz").unwrap();
            (sized("200 OK", "content-encoding: gzip\r\n", &coded), true)
        }
        "/none" => (b"HTTP/1.1 204 No Content\r\n\r\n".to_vec(), true),
        // the server keeps these open: not using them again is the client's part
        "/close" => (sized("200 OK", "connection: close\r\n", b"ok"), true),
        "/old" => (
            b"HTTP/1.0 200 OK\r\ncontent-length: 2\r\n\r\nok".to_vec(),
            true,
        ),
        "/oldkeep" => (
            b"HTTP/1.0 200 OK\r\nconnection: keep-alive\r\ncontent-length: 2\r\n\r\nok".to_vec(),
            true,
        ),
        "/extra" => ([&ok[..], b"HTTP/1.1 200 OK\r\n"].concat(), true),
        "/extrachunk" => ([&chunked(b"ok", 2)[..], b"x"].concat(), true),
        // `close` anywhere in the Connection fields wins
        "/list" => (
            sized("200 OK", "connection: keep-alive, close\r\n", b"ok"),
            true,
        ),
        "/twice" => (
            sized(
                "200 OK",
                "connection: keep-alive\r\nconnection: close\r\n",
                b"ok",
            ),
            true,
        ),
        "/interim" => ([&b"HTTP/1.1 100 Continue\r\n\r\n"[..], &ok].concat(), true),
        "/unchanged" => (
            b"HTTP/1.1 304 Not Modified\r\ncontent-length: 7\r\n\r\n".to_vec(),
            true,
        ),
        "/eof" => (close_delimited(b"ok"), false),
        // closes without saying so
        "/drop" => (ok, false),
        // bytes of its own after the reply, in a later segment: a second whole reply, or a 408 before closing
        "/late" | "/408" => {
            if wire.write_all(&ok).and_then(|()| wire.flush()).is_err() {
                return false;
            }
            thread::sleep(Duration::from_millis(50));
            if path == "/late" {
                (sized("200 OK", "", b"late"), true)
            } else {
                let timeout = b"HTTP/1.1 408 Request Timeout\r\nconnection: close\r\ncontent-length: 0\r\n\r\n";
                (timeout.to_vec(), false)
            }
        }
        // answers only the first request of a connection
        "/once" if nth == 1 => (ok, true),
        "/once" | "/never" => (Vec::new(), false),
        "/half" if nth == 1 => (ok, true),
        "/half" => (b"HTTP/1.1 200".to_vec(), false),
        "/stall" if nth == 1 => (ok, true),
        "/stall" => (Vec::new(), true),
        _ => panic!("path {path}"),
    };
    let sent = wire.write_all(&reply).and_then(|()| wire.flush()).is_ok();
    sent && keep
}

/// A server for any number of connections, each for any number of requests. With `front` it is a proxy of every
/// kind, told apart by the first byte of a connection (`front` is the certificate of the https one), and the
/// server behind the tunnel as well; what opens a tunnel is logged too.
fn serve(tls: Option<&Pki>, front: Option<&Pki>) -> Server {
    let (listener, port) = listen();
    let log = Log::default();
    let tls = tls.map(|p| p.server.clone());
    let front = front.map(|p| p.server.clone());
    let shared = Arc::clone(&log);
    thread::spawn(move || {
        for id in 1.. {
            let sock = accept(&listener);
            let log = Arc::clone(&shared);
            let (tls, front) = (tls.clone(), front.clone());
            thread::spawn(move || {
                let wire: Box<dyn Wire> = match front {
                    None => Box::new(sock),
                    Some(config) => {
                        let mut first = [0];
                        if !matches!(sock.peek(&mut first), Ok(1)) {
                            return;
                        }
                        let via = match first[0] {
                            0x16 => Via::Https, // a TLS handshake record
                            5 => Via::Socks,
                            _ => Via::Http,
                        };
                        let config = (via == Via::Https).then_some(config);
                        let mut wire = over(Box::new(sock), config);
                        for message in open_tunnel(via, &mut *wire) {
                            if !message.is_empty() {
                                log.lock().unwrap().push((id, message));
                            }
                        }
                        wire
                    }
                };
                let mut wire = over(wire, tls);
                for nth in 1.. {
                    let request = read_request(&mut *wire);
                    if request.is_empty() {
                        break;
                    }
                    log.lock().unwrap().push((id, request.clone()));
                    if !respond(&mut *wire, &request, nth) {
                        wire.finish(true);
                        drain(&mut *wire);
                        break;
                    }
                }
            });
        }
    });
    Server { port, log }
}

/// Where a request goes and with what.
fn to(server: &Server, tls: Option<&Pki>, method: &str, path: &str) -> Request {
    let base = match tls {
        None => get(server.port),
        Some(p) => get_tls(server.port, p),
    };
    Request {
        method: method.to_string(),
        target: path.to_string(),
        ..base
    }
}

fn session_after(
    first: &Request,
    second: &Request,
    steps: &[u8],
    idle_ms: i64,
    pause: Duration,
) -> Vec<(Failure, i64, Vec<u8>)> {
    RUN.set(Run {
        replies: Vec::new(),
        pause,
    });
    let timeout_ms = 2_000;
    probe::session(&new_cancel(-1), first, second, steps, idle_ms, timeout_ms);
    let replies = RUN.take().replies;
    assert_eq!(replies.len(), steps.len());
    replies
}

fn session(first: &Request, second: &Request, steps: &[u8]) -> Vec<(Failure, i64, Vec<u8>)> {
    session_after(first, second, steps, 20_000, Duration::ZERO)
}

fn errors(replies: &[(Failure, i64, Vec<u8>)]) -> Vec<Failure> {
    replies.iter().map(|r| r.0).collect()
}

fn all_ok(replies: &[(Failure, i64, Vec<u8>)]) {
    assert_eq!(errors(replies), vec![Failure::No; replies.len()]);
}

fn kept(tls: Option<&Pki>) {
    let server = serve(tls, None);
    let one = to(&server, tls, "GET", "/ok");
    let two = to(&server, tls, "GET", "/chunked");
    let steps = [0, STREAMED, 0, SECOND, SECOND | STREAMED, 0];
    let got = session(&one, &two, &steps);
    all_ok(&got);
    for (step, (_, status, body)) in steps.iter().zip(&got) {
        let want = if step & SECOND == 0 {
            b"ok".to_vec()
        } else {
            pattern(70_000)
        };
        assert!(
            *status == 200 && *body == want,
            "step {step}: {status} {}",
            body.len()
        );
    }
    assert_eq!(server.connections(), [1; 6]);
    for (_, request) in server.log.lock().unwrap().iter() {
        assert!(!String::from_utf8_lossy(request).contains("connection:"));
    }

    // an upload that needs the larger buffer, on a connection made for a request without one
    let server = serve(tls, None);
    let upload = Request {
        body: pattern(200_000),
        ..to(&server, tls, "POST", "/ok")
    };
    all_ok(&session(
        &to(&server, tls, "GET", "/ok"),
        &upload,
        &[0, SECOND, SECOND | STREAMED, 0],
    ));
    assert_eq!(server.connections(), [1; 4]);
    let log = server.log.lock().unwrap();
    assert!(log[1].1.ends_with(&pattern(200_000)) && log[2].1.ends_with(&pattern(200_000)));
}

/// keep_coded is of the request, not of the connection: one that is decoded and one that is not share it.
fn coded_and_not(tls: Option<&Pki>) {
    let server = serve(tls, None);
    let plain = to(&server, tls, "GET", "/coded");
    let raw = Request {
        keep_coded: true,
        ..to(&server, tls, "GET", "/coded")
    };
    let steps = [0, STREAMED, SECOND, SECOND | STREAMED, 0];
    let got = session(&raw, &plain, &steps);
    all_ok(&got);
    let coded = std::fs::read("pattern.gz").unwrap();
    for (step, (_, status, body)) in steps.iter().zip(&got) {
        let want = if step & SECOND == 0 {
            coded.clone()
        } else {
            pattern(1 << 20)
        };
        assert!(
            *status == 200 && *body == want,
            "step {step}: {status} {}",
            body.len()
        );
    }
    assert_eq!(server.connections(), [1; 5]);
    for (step, (_, request)) in steps.iter().zip(server.log.lock().unwrap().iter()) {
        let want = if step & SECOND == 0 {
            "accept-encoding: identity\r\n"
        } else {
            "accept-encoding: gzip, deflate, br\r\n"
        };
        assert!(String::from_utf8_lossy(request).contains(want), "step {step}");
    }
}

/// Which replies leave the connection usable.
fn endings(tls: Option<&Pki>) {
    for (method, path, again) in [
        ("GET", "/oldkeep", true),
        ("GET", "/none", true),
        ("HEAD", "/ok", true),
        ("GET", "/interim", true),
        ("GET", "/unchanged", true),
        ("GET", "/extrachunk", false),
        ("GET", "/list", false),
        ("GET", "/twice", false),
        ("GET", "/close", false),
        ("GET", "/old", false),
        ("GET", "/eof", false),
        ("GET", "/extra", false),
    ] {
        for how in [0, STREAMED] {
            let server = serve(tls, None);
            let request = to(&server, tls, method, path);
            all_ok(&session(&request, &request, &[how, how]));
            let want = if again { [1, 1] } else { [1, 2] };
            assert_eq!(server.connections(), want, "{path} {how}");
        }
    }
    let server = serve(tls, None);
    let big = to(&server, tls, "GET", "/big");
    let small = to(&server, tls, "GET", "/ok");
    // a body left unread, then one read to its end
    let got = session(&big, &small, &[STREAMED | UNREAD, SECOND, STREAMED, SECOND]);
    all_ok(&got);
    assert!(got[2].2 == pattern(1 << 20));
    assert_eq!(server.connections(), [1, 2, 2, 2]);

    // a reply over the limit, and a request that is refused
    for (path, max_body, error) in [
        ("/big", 1000, Failure::TooLarge),
        ("/a b", 1000, Failure::BadRequest),
    ] {
        let server = serve(tls, None);
        let small = to(&server, tls, "GET", "/ok");
        let bad = Request {
            max_body,
            ..to(&server, tls, "GET", path)
        };
        let got = session(&small, &bad, &[0, SECOND, 0]);
        assert_eq!(errors(&got), [Failure::No, error, Failure::No]);
        let seen = server.connections();
        assert_eq!(seen.last(), Some(&2), "{error:?} {seen:?}");
    }
}

/// A server that closed a kept connection, or falls silent on it.
fn gone(tls: Option<&Pki>) {
    // closed while the connection was idle: seen before the next request is sent, which gets a new one
    let pause = Duration::from_millis(100);
    let server = serve(tls, None);
    let drop = to(&server, tls, "GET", "/drop");
    all_ok(&session_after(
        &drop,
        &drop,
        &[0, 0, STREAMED],
        20_000,
        pause,
    ));
    assert_eq!(server.connections(), [1, 2, 3]);

    // any other request is never sent twice: the close is seen before it is sent, and it gets a new connection
    for method in ["POST", "PATCH"] {
        let server = serve(tls, None);
        let drop = to(&server, tls, method, "/drop");
        all_ok(&session_after(&drop, &drop, &[0, 0, 0], 20_000, pause));
        assert_eq!(server.connections(), [1, 2, 3], "{method}");
    }

    // what the server sends on its own while the connection is idle is not the reply to the next request
    let pause = Duration::from_millis(300);
    for path in ["/late", "/408"] {
        for method in ["GET", "POST"] {
            let server = serve(tls, None);
            let first = to(&server, tls, "GET", path);
            let second = to(&server, tls, method, "/ok");
            let got = session_after(&first, &second, &[0, SECOND, SECOND], 20_000, pause);
            all_ok(&got);
            for (_, status, body) in &got {
                assert_eq!((*status, &body[..]), (200, &b"ok"[..]), "{path} {method}");
            }
            assert_eq!(server.connections(), [1, 2, 2], "{path} {method}");
        }
    }

    // closed on reading the request: the server has seen it, so only a repeatable one goes again
    for (method, again) in [
        ("GET", true),
        ("PUT", true),
        ("DELETE", true),
        ("POST", false),
        ("PATCH", false),
    ] {
        let server = serve(tls, None);
        let once = to(&server, tls, method, "/once");
        let got = session(&once, &once, &[0, 0]);
        assert_eq!(got[0].0, Failure::No);
        assert_eq!(got[1].0 == Failure::No, again, "{method} {:?}", got[1].0);
        let want: &[usize] = if again { &[1, 1, 2] } else { &[1, 1] };
        assert_eq!(server.connections(), want, "{method}");
    }

    // sent again once at most
    let server = serve(tls, None);
    let got = session(
        &to(&server, tls, "GET", "/ok"),
        &to(&server, tls, "GET", "/never"),
        &[0, SECOND],
    );
    assert_ne!(got[1].0, Failure::No);
    assert_eq!(server.connections(), [1, 1, 2]);

    // not after part of a reply, and not after a timeout
    for (path, error) in [("/half", Failure::Truncated), ("/stall", Failure::Timeout)] {
        let server = serve(tls, None);
        let request = to(&server, tls, "GET", path);
        let ok = to(&server, tls, "GET", "/ok");
        let got = session(&request, &ok, &[0, 0, SECOND]);
        assert_eq!(errors(&got), [Failure::No, error, Failure::No], "{path}");
        assert_eq!(server.connections(), [1, 1, 2], "{path}");
    }
}

/// What makes a connection the wrong one for a request.
fn targets(tls: Option<&Pki>) {
    let server = serve(tls, None);
    let other = serve(tls, None);
    let here = to(&server, tls, "GET", "/ok");
    all_ok(&session(
        &here,
        &to(&other, tls, "GET", "/ok"),
        &[0, SECOND, 0, 0],
    ));
    assert_eq!(
        (server.connections(), other.connections()),
        (vec![1, 2, 2], vec![1])
    );

    // another stop flag than the socket's
    let server = serve(tls, None);
    let here = to(&server, tls, "GET", "/ok");
    all_ok(&session(
        &here,
        &here,
        &[0, OTHER_STOP, OTHER_STOP | STREAMED, 0],
    ));
    assert_eq!(server.connections(), [1, 2, 2, 3]);

    // idle for too long
    let server = serve(tls, None);
    let here = to(&server, tls, "GET", "/ok");
    all_ok(&session_after(
        &here,
        &here,
        &[0, STREAMED, 0],
        100,
        Duration::from_millis(250),
    ));
    assert_eq!(server.connections(), [1, 2, 3]);

    // other TLS settings
    if let Some(p) = tls {
        let server = serve(tls, None);
        let here = to(&server, tls, "GET", "/ok");
        let trusting = Request {
            extra_ca: [&p.ca[..], &p.ca[..]].concat(),
            ..to(&server, tls, "GET", "/ok")
        };
        all_ok(&session(&here, &trusting, &[0, SECOND, 0]));
        assert_eq!(server.connections(), [1, 2, 3]);
    }
}

/// The CAs of the proxy and, over TLS, of the server behind it.
fn both_cas(tls: Option<&Pki>, front: &Pki) -> Vec<u8> {
    let mut cas = front.ca.clone();
    if let Some(p) = tls {
        cas.extend_from_slice(&p.ca);
    }
    cas
}

/// An http or https proxy, and another Proxy-Authorization for it.
fn through_proxy(tls: Option<&Pki>, front: &Pki, kind: Via) {
    let proxy = serve(tls, Some(front));
    let via = |auth: &str| Request {
        secure: tls.is_some(),
        host: "server.invalid".to_string(),
        port: 8080,
        extra_ca: both_cas(tls, front),
        proxy_kind: kind.kind(),
        proxy_host: HOST.to_string(),
        proxy_port: proxy.port,
        proxy_auth: auth.to_string(),
        target: "/ok".to_string(),
        ..get(0)
    };
    // the certificate is for the address, so the tunnel over TLS names it as the server
    let named = |mut request: Request| {
        if tls.is_some() {
            request.host = HOST.to_string();
        }
        request
    };
    let steps = [0, STREAMED, SECOND, SECOND];
    all_ok(&session(&named(via("")), &named(via("Basic dTpw")), &steps));
    let seen: Vec<(usize, bool)> = proxy
        .seen()
        .iter()
        .map(|(id, line)| (*id, line.starts_with("CONNECT ")))
        .collect();
    assert_eq!(
        seen,
        [
            (1, true),
            (1, false),
            (1, false),
            (2, true),
            (2, false),
            (2, false)
        ]
    );

    // a body that arrives in many pieces, handed out as a stream
    let big = Request {
        target: "/big".to_string(),
        ..named(via(""))
    };
    let got = session(&big, &big, &[STREAMED, SECOND | STREAMED]);
    all_ok(&got);
    assert!(got.iter().all(|reply| reply.2 == pattern(1 << 20)));
    // both of them through one tunnel
    assert_eq!(proxy.connections()[6..], [3, 3, 3]);

    // a body kept coded comes through the tunnel as it came, and identity is asked for inside it
    let raw = Request {
        target: "/coded".to_string(),
        keep_coded: true,
        ..named(via(""))
    };
    let got = session(&raw, &raw, &[0, STREAMED]);
    all_ok(&got);
    let coded = std::fs::read("pattern.gz").unwrap();
    assert!(got.iter().all(|reply| reply.2 == coded));
    let log = proxy.log.lock().unwrap();
    for (_, request) in &log[log.len() - 2..] {
        assert!(String::from_utf8_lossy(request).contains("accept-encoding: identity\r\n"));
    }
}

/// A tunnel is opened once and carries request after request; another kind of proxy, user or password makes a
/// new connection.
fn kept_tunnels(tls: Option<&Pki>, front: &Pki) {
    use Via::{Http, Https, Socks};
    for (one, two) in [
        ((Https, "", ""), (Socks, "", "")),
        ((Socks, "", ""), (Https, "", "")),
        ((Http, "", ""), (Https, "", "")),
        ((Http, "", ""), (Socks, "", "")),
        ((Socks, "u", "p"), (Socks, "v", "p")),
        ((Socks, "u", "p"), (Socks, "u", "q")),
        ((Socks, "", ""), (Socks, "u", "p")),
    ] {
        let proxy = serve(tls, Some(front));
        let request = |(kind, user, password): (Via, &str, &str)| {
            let base = to(&proxy, tls, "GET", "/ok");
            Request {
                // the certificate behind the tunnel is for the address
                host: if tls.is_some() {
                    HOST.to_string()
                } else {
                    "server.invalid".to_string()
                },
                port: 8080,
                extra_ca: both_cas(tls, front),
                proxy_kind: kind.kind(),
                proxy_host: HOST.to_string(),
                proxy_port: proxy.port,
                proxy_user: user.to_string(),
                proxy_password: password.to_string(),
                ..base
            }
        };
        let steps = [0, STREAMED, SECOND, SECOND | STREAMED, 0];
        all_ok(&session(&request(one), &request(two), &steps));

        // CONNECT, or the greeting, the password if there is one and the SOCKS connect
        let opening = |(kind, user, _): (Via, &str, &str)| match kind {
            Http | Https => vec!["connect"],
            Socks if user.is_empty() => vec!["socks"; 2],
            Socks => vec!["socks"; 3],
        };
        let mut want: Vec<(usize, &str)> = Vec::new();
        for (id, case, gets) in [(1, one, 2), (2, two, 2), (3, one, 1)] {
            let messages = opening(case).into_iter().chain(vec!["get"; gets]);
            want.extend(messages.map(|what| (id, what)));
        }
        let got: Vec<(usize, &str)> = proxy
            .log
            .lock()
            .unwrap()
            .iter()
            .map(|(id, message)| {
                let what = if message.starts_with(b"CONNECT ") {
                    "connect"
                } else if message.starts_with(b"GET ") {
                    "get"
                } else {
                    "socks"
                };
                (*id, what)
            })
            .collect();
        assert_eq!(got, want, "{one:?} {two:?}");
    }
}

pub fn tests() {
    let p = certificates((2000, 2999));
    let front = certificates((2000, 2999));
    for tls in [None, Some(&p)] {
        kept(tls);
        coded_and_not(tls);
        endings(tls);
        gone(tls);
        targets(tls);
        through_proxy(tls, &front, Via::Http);
        through_proxy(tls, &front, Via::Https);
        kept_tunnels(tls, &front);
        println!(
            "kept connections: {} ok",
            if tls.is_some() { "TLS" } else { "plain" }
        );
    }
}
