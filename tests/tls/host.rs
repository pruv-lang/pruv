//! pkgs/tls/client.pruv against TLS servers on loopback, built with foreign checks on and off.
mod checked;
mod generated;
mod pki;

use pki::{good, Pki, NAME};
use pruv_fs::{new_cancel, share_cancel, Cancel};
use rustls::{ServerConnection, Stream};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
struct Got {
    net: i64,
    tls: i64,
    full: bool,
    sent: i64,
    got: i64,
    pinned: bool,
    ended: bool,
}

type Exchange = fn(&Cancel, i64, &str, &[u8], &[u8], &mut [u8], &mut [u8], i64, i64) -> Got;

macro_rules! exchange_of {
    ($module:ident) => {
        |stop, port, name, ca, request, reply, pin, timeout, wire| {
            let o = $module::exchange(
                stop,
                "127.0.0.1",
                port,
                name,
                ca,
                request,
                reply,
                pin,
                timeout,
                wire,
            );
            Got {
                net: o.net,
                tls: o.tls,
                full: o.full,
                sent: o.sent,
                got: o.got,
                pinned: o.pinned,
                ended: o.ended,
            }
        }
    };
}

/// A server for one connection.
fn serve(f: impl FnOnce(TcpStream) + Send + 'static) -> (i64, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = i64::from(listener.local_addr().unwrap().port());
    let thread = thread::spawn(move || {
        let (sock, _) = listener.accept().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        f(sock);
    });
    (port, thread)
}

/// Reads until the client closes, so this side never resets the connection.
fn drain(sock: &mut TcpStream) {
    let mut buf = [0; 4096];
    while let Ok(1..) = sock.read(&mut buf) {}
}

/// Reads `request` bytes, answers with `reply`, then ends with or without close_notify.
fn tls_server(p: &Pki, request: Vec<u8>, reply: Vec<u8>, clean: bool) -> (i64, JoinHandle<()>) {
    let config = p.server.clone();
    serve(move |mut sock| {
        let mut conn = ServerConnection::new(config).unwrap();
        let mut got = vec![0; request.len()];
        // fails when the client rejects the certificate
        if Stream::new(&mut conn, &mut sock)
            .read_exact(&mut got)
            .is_ok()
        {
            assert_eq!(got, request);
            Stream::new(&mut conn, &mut sock).write_all(&reply).unwrap();
            if clean {
                conn.send_close_notify();
            }
            while conn.wants_write() {
                if conn.write_tls(&mut sock).is_err() {
                    break;
                }
            }
            if !clean {
                let _ = sock.shutdown(std::net::Shutdown::Write);
            }
        } else {
            while conn.wants_write() && conn.write_tls(&mut sock).is_ok() {}
        }
        drain(&mut sock);
    })
}

struct Ran {
    out: Got,
    reply: Vec<u8>,
    pin: [u8; 32],
}

fn run(x: Exchange, port: i64, name: &str, ca: &[u8], request: &[u8], room: usize) -> Ran {
    let mut reply = vec![0; room];
    let mut pin = [0; 32];
    let out = x(
        &new_cancel(-1),
        port,
        name,
        ca,
        request,
        &mut reply,
        &mut pin,
        20_000,
        1 << 30,
    );
    reply.truncate(out.got as usize);
    Ran { out, reply, pin }
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

fn good_exchanges(x: Exchange) {
    let p = good();
    // exact room, spare room, more than the handle buffers in each direction
    for (request, reply, room) in [(4, 5, 5), (4, 5, 64), (200_000, 300_000, 300_000)] {
        let (request, reply) = (pattern(request), pattern(reply));
        let (port, server) = tls_server(&p, request.clone(), reply.clone(), true);
        let ran = run(x, port, NAME, &p.ca, &request, room);
        server.join().unwrap();
        let want = Got {
            net: 0,
            tls: 0,
            full: false,
            sent: request.len() as i64,
            got: reply.len() as i64,
            pinned: true,
            ended: true,
        };
        assert_eq!(ran.out, want);
        assert_eq!(ran.reply, reply);
        let digest = ring::digest::digest(&ring::digest::SHA256, &p.leaf);
        assert_eq!(&ran.pin[..], digest.as_ref());
    }
    // a reply that does not fit
    let (port, server) = tls_server(&p, b"ping".to_vec(), pattern(100), true);
    let ran = run(x, port, NAME, &p.ca, b"ping", 99);
    server.join().unwrap();
    assert!(ran.out.full);
    assert_eq!((ran.out.net, ran.out.tls, ran.out.got), (0, 0, 99));
    assert_eq!(ran.reply, pattern(99));
    // a wire budget smaller than the handshake
    let (port, server) = tls_server(&p, b"ping".to_vec(), b"pong".to_vec(), true);
    let mut reply = [0; 8];
    let out = x(
        &new_cancel(-1),
        port,
        NAME,
        &p.ca,
        b"ping",
        &mut reply,
        &mut [0; 32],
        20_000,
        100,
    );
    server.join().unwrap();
    assert_eq!((out.full, out.got, out.sent), (true, 0, 0));
}

fn rejected(x: Exchange, p: &Pki, name: &str, ca: &[u8], code: i64) {
    let (port, server) = tls_server(p, b"ping".to_vec(), b"pong".to_vec(), true);
    let ran = run(x, port, name, ca, b"ping", 8);
    server.join().unwrap();
    assert_eq!(
        (ran.out.net, ran.out.tls, ran.out.sent, ran.out.got),
        (0, code, 0, 0)
    );
    assert!(!ran.out.pinned);
}

fn refusals(x: Exchange) {
    let p = good();
    rejected(x, &p, "other.test", &p.ca, 4);
    rejected(x, &p, NAME, &good().ca, 3);
    rejected(x, &p, NAME, &[], 3);
    let old = pki::pki((2000, 2001));
    rejected(x, &old, NAME, &old.ca, 5);
    // refused before any connection
    for (name, ca, code) in [
        ("not a name", &b""[..], 1),
        (NAME, &b"no certificate"[..], 2),
    ] {
        let ran = run(x, 1, name, ca, b"ping", 8);
        assert_eq!((ran.out.net, ran.out.tls, ran.out.got), (0, code, 0));
    }
}

fn broken_peers(x: Exchange) {
    // the stream ends without close_notify: the bytes are kept, the result is not success
    let p = good();
    let (port, server) = tls_server(&p, b"ping".to_vec(), b"po".to_vec(), false);
    let ran = run(x, port, NAME, &p.ca, b"ping", 8);
    server.join().unwrap();
    assert_eq!((ran.out.net, ran.out.tls, ran.out.got), (0, 8, 2));
    assert_eq!(ran.reply, b"po");
    // closed during the handshake
    let (port, server) = serve(|mut sock| {
        let _ = sock.read(&mut [0; 4096]).unwrap();
        sock.shutdown(std::net::Shutdown::Write).unwrap();
        drain(&mut sock);
    });
    let ran = run(x, port, NAME, &p.ca, b"ping", 8);
    server.join().unwrap();
    assert_eq!((ran.out.net, ran.out.tls, ran.out.got), (0, 8, 0));
    // not TLS
    let (port, server) = serve(|mut sock| {
        let _ = sock.read(&mut [0; 4096]).unwrap();
        sock.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").unwrap();
        drain(&mut sock);
    });
    let ran = run(x, port, NAME, &p.ca, b"ping", 8);
    server.join().unwrap();
    assert_eq!((ran.out.net, ran.out.tls, ran.out.got), (0, 7, 0));
}

/// Runs against `server` and returns the net error and how long it took.
fn stopped_handshake(
    x: Exchange,
    stop: Cancel,
    timeout: i64,
    server: impl FnOnce(TcpStream) + Send + 'static,
) -> (i64, Duration) {
    let p = good();
    let (port, server) = serve(server);
    let start = Instant::now();
    let out = x(
        &stop,
        port,
        NAME,
        &p.ca,
        b"ping",
        &mut [0; 8],
        &mut [0; 32],
        timeout,
        1 << 30,
    );
    let took = start.elapsed();
    server.join().unwrap();
    assert_eq!((out.tls, out.sent, out.got, out.pinned), (0, 0, 0, false));
    (out.net, took)
}

fn deadlines_and_cancel(x: Exchange) {
    let limit = Duration::from_secs(10);
    // a silent server
    let (net, took) = stopped_handshake(x, new_cancel(-1), 500, |mut sock| drain(&mut sock));
    assert_eq!(net, 6);
    assert!(
        took >= Duration::from_millis(400) && took < limit,
        "{took:?}"
    );
    // a server that keeps every single read short of its own limit
    let (net, took) = stopped_handshake(x, new_cancel(-1), 500, |mut sock| {
        let _ = sock.read(&mut [0; 4096]).unwrap();
        // the header of a 16 KiB handshake record, then one byte at a time
        sock.write_all(&[22, 3, 3, 0x40, 0]).unwrap();
        for _ in 0..600 {
            if sock.write_all(&[0]).is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    });
    assert_eq!(net, 6);
    assert!(took < limit, "{took:?}");
    // cancelled once the ClientHello is here
    let stop = new_cancel(-1);
    let other = share_cancel(&stop);
    let (net, took) = stopped_handshake(x, stop, 60_000, move |mut sock| {
        let _ = sock.read(&mut [0; 4096]).unwrap();
        other.cancel();
        drain(&mut sock);
    });
    assert_eq!(net, 7);
    assert!(took < limit, "{took:?}");
}

fn main() {
    for x in [exchange_of!(checked) as Exchange, exchange_of!(generated)] {
        good_exchanges(x);
        refusals(x);
        broken_peers(x);
        deadlines_and_cancel(x);
    }
    println!("tls client: ok");
}
