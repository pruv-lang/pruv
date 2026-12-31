//! The stream API of pkgs/fetch (probe.pruv) against servers on loopback.
use super::*;
use crate::probe;
use std::cell::RefCell;

/// What the running `follow` has handed out, and whom to tell.
#[derive(Default)]
struct Seen {
    head: Option<(i64, i64)>,
    body: Vec<u8>,
    pieces: usize,
    /// told the length of the body after every piece
    tell: Option<mpsc::Sender<usize>>,
    /// cancels once the body is at least this long
    cancel: Option<(usize, Cancel)>,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
}

pub fn on_head(status: i64, encoding: i64) {
    SEEN.with_borrow_mut(|s| s.head = Some((status, encoding)));
}

pub fn on_piece(piece: &[u8]) {
    SEEN.with_borrow_mut(|s| {
        assert!(!piece.is_empty());
        s.body.extend_from_slice(piece);
        s.pieces += 1;
        if let Some(tell) = &s.tell {
            let _ = tell.send(s.body.len());
        }
        if let Some((at, flag)) = &s.cancel {
            if s.body.len() >= *at {
                flag.cancel();
            }
        }
    });
}

struct Followed {
    error: Failure,
    seen: Seen,
}

pub(super) fn failure(code: i64) -> Failure {
    use Failure::*;
    [
        No, BadRequest, Net, Timeout, Cancelled, Tls, Proxy, BadResponse, Truncated, TooLarge,
        Encoding, BadRange,
    ][code as usize]
}

fn follow(stop: &Cancel, request: &Request, open_ms: i64, read_ms: i64, seen: Seen) -> Followed {
    SEEN.set(seen);
    let code = probe::follow(stop, request, open_ms, read_ms);
    Followed {
        error: failure(code),
        seen: SEEN.take(),
    }
}

/// The streamed reply and the whole one, from the same server bytes.
fn same_as_fetch(tls: Option<&Pki>, reply: Vec<Vec<u8>>, clean: bool, change: fn(&mut Request)) {
    let request_to = |port| {
        let mut request = match tls {
            None => get(port),
            Some(p) => get_tls(port, p),
        };
        change(&mut request);
        request
    };
    let (port, server) = origin(tls, reply.clone(), clean);
    let whole = run(&request_to(port));
    server.join().unwrap();
    let (port, server) = origin(tls, reply.clone(), clean);
    let got = follow(&new_cancel(-1), &request_to(port), 20_000, 20_000, Seen::default());
    server.join().unwrap();
    let what = String::from_utf8_lossy(&reply.concat()[..reply.concat().len().min(200)]).into_owned();
    assert_eq!(got.error, whole.error, "{what:?}");
    if whole.status != 0 && whole.error != Failure::BadResponse {
        assert_eq!(got.seen.head, Some((whole.status, whole.encoding)), "{what:?}");
    }
    if whole.error == Failure::TooLarge {
        // how much came before the limit depends on where the reads fell
        assert!(got.seen.body.len() as i64 <= request_to(port).max_body);
    } else {
        assert!(got.seen.body == whole.body, "the body differs: {what:?}");
    }
}

fn whole_replies() {
    let p = certificates((2000, 2999));
    let keep: fn(&mut Request) = |_| {};
    let body = pattern(300_000);
    let small = pattern(600);
    for tls in [None, Some(&p)] {
        for reply in [
            vec![sized("200 OK", "x-kind: a\r\n", &body)],
            vec![sized("404 Not Found", "", b"no")],
            vec![sized("204 No Content", "", b"")],
            vec![chunked(&body, 4000)],
            vec![close_delimited(&body)],
            pieces(&chunked(&small, 37), 3),
            pieces(&sized("200 OK", "", &small), 1),
            vec![b"HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\nabc".to_vec()],
            vec![b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n".to_vec()],
            vec![b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\nzz\r\n".to_vec()],
            vec![b"HTTP/1.1 200 OK\r\ncontent-len".to_vec()],
            vec![b"garbage\r\n\r\n".to_vec()],
        ] {
            same_as_fetch(tls, reply, true, keep);
        }
    }
    // without close_notify the end of a close-delimited body cannot be trusted
    same_as_fetch(Some(&p), vec![close_delimited(&small)], false, keep);
    for reply in [
        sized("200 OK", "", &pattern(2000)),
        chunked(&pattern(2000), 100),
        close_delimited(&pattern(2000)),
    ] {
        same_as_fetch(None, vec![reply], true, |r| r.max_body = 1000);
    }
    same_as_fetch(None, vec![sized("200 OK", "", &small)], true, |r| {
        r.method = "HEAD".to_string()
    });
    same_as_fetch(
        None,
        vec![b"HTTP/1.1 206 Partial Content\r\ncontent-range: bytes 5-9/10\r\ncontent-length: 5\r\n\r\nfghij".to_vec()],
        true,
        |r| r.range_from = 5,
    );
    // a part handed out in several pieces: whole, shorter than it says, and cut
    let part = b"HTTP/1.1 206 Partial Content\r\ncontent-range: bytes 5-9/10\r\n";
    for rest in [
        &b"content-length: 5\r\n\r\nfghij"[..],
        b"transfer-encoding: chunked\r\n\r\n2\r\nfg\r\n0\r\n\r\n",
        b"\r\nfgh",
    ] {
        let reply = [&part[..], rest].concat();
        same_as_fetch(None, pieces(&reply, 1), true, |r| r.range_from = 5);
    }
    // an interim reply first
    let interim = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\ndone";
    same_as_fetch(None, pieces(interim, 3), true, keep);
    // a request with a body
    same_as_fetch(None, vec![sized("200 OK", "", b"got")], true, |r| {
        r.method = "POST".to_string();
        r.body = pattern(200_000);
    });
    for (name, file) in [
        ("gzip", "pattern.gz"),
        ("deflate", "pattern.zlib"),
        ("deflate", "pattern.raw"),
        ("br", "pattern.br"),
        ("br", "zeros.br"),
    ] {
        let coded = std::fs::read(file).unwrap();
        let extra = format!("content-encoding: {name}\r\n");
        let reply = sized("200 OK", &extra, &coded);
        same_as_fetch(None, pieces(&reply, 1000), true, keep);
        // cut short
        same_as_fetch(None, vec![sized("200 OK", &extra, &coded[..coded.len() / 2])], true, keep);
        // not decoded
        let raw: fn(&mut Request) = |r| r.keep_coded = true;
        same_as_fetch(None, pieces(&reply, 1000), true, raw);
        let (port, server) = origin(None, pieces(&reply, 1000), true);
        let request = Request {
            keep_coded: true,
            ..get(port)
        };
        let got = follow(&new_cancel(-1), &request, 20_000, 20_000, Seen::default());
        server.join().unwrap();
        assert_eq!(got.error, Failure::No, "{name} {file}");
        assert!(got.seen.body == coded, "{name} {file}");
    }
    // a part of a coded body, which only keep_coded takes
    let part = b"HTTP/1.1 206 Partial Content\r\ncontent-encoding: gzip\r\ncontent-range: bytes 5-9/10\r\ncontent-length: 5\r\n\r\nfghij";
    for change in [
        (|r| r.range_from = 5) as fn(&mut Request),
        |r| {
            r.range_from = 5;
            r.keep_coded = true;
        },
    ] {
        same_as_fetch(None, pieces(part, 1), true, change);
    }
}

#[derive(Clone, Copy)]
enum Framing {
    Chunked,
    Length,
    Close,
}

#[derive(Clone, Copy)]
enum End {
    /// the server stays silent and the client cancels after the last event
    Cancel,
    /// the server stays silent until the per-read deadline passes
    Silence,
    /// the server ends the body
    Finish,
}

/// A server that sends one event, waits until the client has been handed it, and goes on. `wire_events` is what
/// goes out and `events` what the client must get. A server whose client does not get an event in time fails.
fn live(
    tls: Option<&Pki>,
    framing: Framing,
    end: End,
    encoding: &str,
    wire_events: &[Vec<u8>],
    events: &[Vec<u8>],
    pause: Duration,
) {
    let total: usize = events.iter().map(Vec::len).sum();
    let head = match framing {
        Framing::Chunked => "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n".to_string(),
        Framing::Length => {
            let length: usize = wire_events.iter().map(Vec::len).sum();
            // one byte more than is sent when the body must not end
            let more = usize::from(!matches!(end, End::Finish));
            format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n", length + more)
        }
        Framing::Close => "HTTP/1.1 200 OK\r\n".to_string(),
    } + encoding
        + "\r\n";
    let (listener, port) = listen();
    let server_tls = tls.map(|p| Pki {
        ca: p.ca.clone(),
        leaf: p.leaf.clone(),
        server: p.server.clone(),
    });
    let (tell, told) = mpsc::channel::<usize>();
    let outgoing = wire_events.to_vec();
    let ends: Vec<usize> = events
        .iter()
        .scan(0, |sum, e| {
            *sum += e.len();
            Some(*sum)
        })
        .collect();
    let server = thread::spawn(move || {
        let mut wire = wrap(accept(&listener), server_tls.as_ref());
        read_request(&mut *wire);
        wire.write_all(head.as_bytes()).unwrap();
        wire.flush().unwrap();
        let mut handed = 0;
        for (event, want) in outgoing.iter().zip(ends) {
            thread::sleep(pause);
            let framed = match framing {
                Framing::Chunked => {
                    let mut out = format!("{:x}\r\n", event.len()).into_bytes();
                    out.extend_from_slice(event);
                    out.extend_from_slice(b"\r\n");
                    out
                }
                Framing::Length | Framing::Close => event.clone(),
            };
            wire.write_all(&framed).unwrap();
            wire.flush().unwrap();
            while handed < want {
                handed = told.recv_timeout(Duration::from_secs(10)).expect("an event was held back");
            }
        }
        if let End::Finish = end {
            if let Framing::Chunked = framing {
                wire.write_all(b"0\r\n\r\n").unwrap();
                wire.flush().unwrap();
            }
            wire.finish(true);
        }
        // until the client closes
        drain(&mut *wire);
    });
    let request = match tls {
        None => get(port),
        Some(p) => get_tls(port, p),
    };
    let stop = new_cancel(-1);
    let seen = Seen {
        tell: Some(tell),
        cancel: matches!(end, End::Cancel).then(|| (total, share_cancel(&stop))),
        ..Seen::default()
    };
    let read_ms = if let End::Silence = end { 1_000 } else { 20_000 };
    let started = Instant::now();
    let got = follow(&stop, &request, 20_000, read_ms, seen);
    server.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(15));
    assert_eq!(
        got.error,
        match end {
            End::Cancel => Failure::Cancelled,
            End::Silence => Failure::Timeout,
            End::Finish => Failure::No,
        }
    );
    assert_eq!(got.seen.head.map(|h| h.0), Some(200));
    assert!(got.seen.body == events.concat(), "the events differ");
    assert!(got.seen.pieces >= events.iter().filter(|e| !e.is_empty()).count());
}

fn live_replies() {
    let p = certificates((2000, 2999));
    let events: Vec<Vec<u8>> = (0..5).map(|i| format!("data: {i}\n\n").into_bytes()).collect();
    let now = Duration::ZERO;
    for tls in [None, Some(&p)] {
        for framing in [Framing::Chunked, Framing::Length, Framing::Close] {
            for end in [End::Cancel, End::Silence, End::Finish] {
                live(tls, framing, end, "", &events, &events, now);
            }
        }
    }
    // the deadline is for one read: together the pauses are longer than it
    live(None, Framing::Chunked, End::Silence, "", &events, &events, Duration::from_millis(300));
    // one gzip stream, flushed after every event (check.py)
    let coded: Vec<Vec<u8>> = (0..4)
        .map(|i| std::fs::read(format!("event{i}.gz")).unwrap())
        .collect();
    let mut plain: Vec<Vec<u8>> = (0..3).map(|i| format!("data: {i}\n\n").into_bytes()).collect();
    for tls in [None, Some(&p)] {
        for end in [End::Cancel, End::Silence] {
            live(tls, Framing::Chunked, end, "content-encoding: gzip\r\n", &coded[..3], &plain, now);
        }
    }
    plain.push(Vec::new()); // the trailer of the stream adds nothing
    live(None, Framing::Close, End::Finish, "content-encoding: gzip\r\n", &coded, &plain, now);
}

/// Cancelled by another thread while a read waits for a server that says nothing.
fn cancel_while_waiting(tls: Option<&Pki>) {
    let (port, server) = origin_silent(tls);
    let request = match tls {
        None => get(port),
        Some(p) => get_tls(port, p),
    };
    let stop = new_cancel(-1);
    let flag = share_cancel(&stop);
    let setter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        flag.cancel();
    });
    let started = Instant::now();
    let got = follow(&stop, &request, 20_000, 20_000, Seen::default());
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!((got.error, got.seen.pieces), (Failure::Cancelled, 0));
    assert_eq!(got.seen.head.map(|h| h.0), Some(200));
    setter.join().unwrap();
    server.join().unwrap();
}

/// Sends a head and then nothing until the client closes.
fn origin_silent(tls: Option<&Pki>) -> (i64, JoinHandle<()>) {
    let (listener, port) = listen();
    let tls = tls.map(|p| Pki {
        ca: p.ca.clone(),
        leaf: p.leaf.clone(),
        server: p.server.clone(),
    });
    let thread = thread::spawn(move || {
        let mut wire = wrap(accept(&listener), tls.as_ref());
        read_request(&mut *wire);
        wire.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")
            .unwrap();
        wire.flush().unwrap();
        drain(&mut *wire);
    });
    (port, thread)
}

/// Refusals, the limit on an endless body and a range of timeouts.
fn limits() {
    let (listener, port) = listen();
    listener.set_nonblocking(true).unwrap();
    for open_ms in [0, -1, 86_400_001] {
        let got = follow(&new_cancel(-1), &get(port), open_ms, 1_000, Seen::default());
        assert_eq!((got.error, got.seen.head), (Failure::BadRequest, None));
    }
    let bad = Request {
        target: "/a b".to_string(),
        ..get(port)
    };
    let got = follow(&new_cancel(-1), &bad, 1_000, 1_000, Seen::default());
    assert_eq!((got.error, got.seen.pieces), (Failure::BadRequest, 0));
    let got = follow(&new_cancel(0), &get(port), 1_000, 1_000, Seen::default());
    assert_eq!((got.error, got.seen.pieces), (Failure::Cancelled, 0));
    assert!(listener.accept().is_err(), "a connection was made");
    drop(listener);
    let got = follow(&new_cancel(-1), &get(port), 5_000, 1_000, Seen::default());
    assert_eq!((got.error, got.seen.head), (Failure::Net, None));

    let (port, server) = answer(b"HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\n");
    let got = follow(&new_cancel(-1), &get(port), 5_000, 0, Seen::default());
    assert_eq!(got.error, Failure::BadRequest);
    server.join().unwrap();

    // one gzip stream flushed after every byte is several times what it decodes to (check.py)
    let coded = std::fs::read("flushed.gz").unwrap();
    assert!(coded.len() > 3 * 20_000 + 65536);
    let reply = sized("200 OK", "content-encoding: gzip\r\n", &coded);
    let (port, server) = answer(&reply);
    let request = Request {
        max_body: 20_000,
        ..get(port)
    };
    let got = follow(&new_cancel(-1), &request, 20_000, 20_000, Seen::default());
    assert_eq!(got.error, Failure::No);
    assert!(got.seen.body == vec![b'x'; 20_000]);
    server.join().unwrap();

    // events without end: the limit is on all the pieces together
    let (listener, port) = listen();
    let server = thread::spawn(move || {
        let mut wire = wrap(accept(&listener), None);
        read_request(&mut *wire);
        wire.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")
            .unwrap();
        while wire.write_all(b"8\r\ndata: x\n\r\n").is_ok() {}
    });
    let request = Request {
        max_body: 100_000,
        ..get(port)
    };
    let got = follow(&new_cancel(-1), &request, 5_000, 5_000, Seen::default());
    assert_eq!(got.error, Failure::TooLarge);
    assert!(got.seen.body.len() > 90_000 && got.seen.body.len() <= 100_000);
    server.join().unwrap();
}

pub fn tests() {
    whole_replies();
    println!("stream: whole replies ok");
    live_replies();
    cancel_while_waiting(None);
    cancel_while_waiting(Some(&certificates((2000, 2999))));
    println!("stream: live replies ok");
    limits();
    println!("stream: limits ok");
}
