//! One side of bench/fetch in one process: the loopback server, or a client that makes `count` requests with
//! pkgs/fetch or with the hand Rust of tests/fetch.
//! Arguments: "serve", or "pruv"|"hand"|"pruv-kept"|"hand-kept" "http"|"https" port ca-file target count. The
//! "-kept" sides make all the requests on one kept connection. The server answers "/stats" with the number of
//! connections it has accepted.
mod generated;
mod hand;
mod kept;
mod pki;

use rustls::{ServerConnection, StreamOwned};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const BIG: usize = 256 << 20;
const SMALL: usize = 200;
const BLOCK: usize = 65536;
static ACCEPTED: AtomicUsize = AtomicUsize::new(0);

fn length_of(target: &str) -> usize {
    if target == "/small" {
        SMALL
    } else {
        BIG
    }
}

fn reply(wire: &mut impl Write, target: &str) -> std::io::Result<()> {
    let block = vec![b'x'; BLOCK];
    if target == "/chunked" {
        wire.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")?;
        let mut chunk = format!("{:x}\r\n", 16384).into_bytes();
        chunk.extend_from_slice(&block[..16384]);
        chunk.extend_from_slice(b"\r\n");
        let four = chunk.repeat(4);
        for _ in 0..BIG / (4 * 16384) {
            wire.write_all(&four)?;
        }
        wire.write_all(b"0\r\n\r\n")?;
    } else {
        let mut left = length_of(target);
        let mut head =
            format!("HTTP/1.1 200 OK\r\ncontent-type: a/b\r\ncontent-length: {left}\r\n\r\n")
                .into_bytes();
        let first = left.min(SMALL);
        head.extend_from_slice(&block[..first]);
        wire.write_all(&head)?;
        left -= first;
        while left > 0 {
            let n = left.min(BLOCK);
            wire.write_all(&block[..n])?;
            left -= n;
        }
    }
    wire.flush()
}

/// Requests of one connection until the client closes it; a client that asked for that reads its reply first.
fn serve_one(mut wire: impl Read + Write) {
    let mut got = Vec::new();
    let mut buf = [0; 4096];
    loop {
        got.clear();
        while !got.windows(4).any(|w| w == b"\r\n\r\n") {
            match wire.read(&mut buf) {
                Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                _ => return,
            }
        }
        let target = String::from_utf8_lossy(&got)
            .split(' ')
            .nth(1)
            .unwrap_or("/small")
            .to_string();
        let sent = if target == "/stats" {
            let count = ACCEPTED.load(Ordering::SeqCst).to_string();
            write!(wire, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{count}", count.len())
                .and_then(|()| wire.flush())
        } else {
            reply(&mut wire, &target)
        };
        if sent.is_err() {
            return;
        }
    }
}

fn serve() {
    let p = pki::pki_named("127.0.0.1", (2000, 2999), rustls::DEFAULT_VERSIONS);
    let plain = TcpListener::bind("127.0.0.1:0").unwrap();
    let sealed = TcpListener::bind("127.0.0.1:0").unwrap();
    std::fs::write("ca.pem", &p.ca).unwrap();
    println!(
        "{} {}",
        plain.local_addr().unwrap().port(),
        sealed.local_addr().unwrap().port()
    );
    std::io::stdout().flush().unwrap();
    thread::spawn(move || {
        for sock in plain.incoming().flatten() {
            // a server that lets Nagle hold its second small write would time the delayed ACK, not the client
            sock.set_nodelay(true).unwrap();
            ACCEPTED.fetch_add(1, Ordering::SeqCst);
            thread::spawn(move || serve_one(sock));
        }
    });
    let config = p.server.clone();
    thread::spawn(move || {
        for sock in sealed.incoming().flatten() {
            sock.set_nodelay(true).unwrap();
            ACCEPTED.fetch_add(1, Ordering::SeqCst);
            let config = Arc::clone(&config);
            thread::spawn(move || {
                let conn = ServerConnection::new(config).unwrap();
                serve_one(StreamOwned::<ServerConnection, TcpStream>::new(conn, sock))
            });
        }
    });
    // until the runner closes stdin
    let mut line = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut line);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "serve" {
        return serve();
    }
    let secure = args[2] == "https";
    let port: u16 = args[3].parse().unwrap();
    let ca = std::fs::read(&args[4]).unwrap();
    let target = args[5].clone();
    let count: usize = args[6].parse().unwrap();
    let want = length_of(&target);

    let request = generated::Request {
        secure,
        host: "127.0.0.1".to_string(),
        port: i64::from(port),
        method: "GET".to_string(),
        target: target.clone(),
        headers: Vec::new(),
        body: Vec::new(),
        range_from: -1,
        proxy_kind: generated::ProxyKind::Http,
        proxy_host: String::new(),
        proxy_port: 0,
        proxy_auth: String::new(),
        proxy_user: String::new(),
        proxy_password: String::new(),
        extra_ca: ca.clone(),
        max_body: BIG as i64,
        keep_coded: false,
    };
    let call = hand::Call {
        secure,
        host: "127.0.0.1",
        port,
        target: &target,
        ca: &ca,
        range_from: None,
        max_body: BIG,
    };
    let stop = pruv_fs::new_cancel(-1);
    let never = AtomicBool::new(false);
    let mut slot = None;
    let started = Instant::now();
    if args[1] == "pruv-kept" {
        let request = kept::pruv_p_t_2_5_fetch_7_Request {
            secure,
            host: "127.0.0.1".to_string(),
            port: i64::from(port),
            method: "GET".to_string(),
            target: target.clone(),
            headers: Vec::new(),
            body: Vec::new(),
            range_from: -1,
            proxy_kind: kept::pruv_p_t_2_5_fetch_9_ProxyKind::Http,
            proxy_host: String::new(),
            proxy_port: 0,
            proxy_auth: String::new(),
            proxy_user: String::new(),
            proxy_password: String::new(),
            extra_ca: ca.clone(),
            max_body: BIG as i64,
            keep_coded: false,
        };
        assert_eq!(kept::many(&stop, &request, count as i64), (want * count) as i64);
        println!("{}", started.elapsed().as_nanos() / count as u128);
        return;
    }
    for _ in 0..count {
        let length = if args[1] == "pruv" {
            let reply = generated::fetch(&stop, &request, 600_000);
            assert_eq!(
                reply.error,
                generated::Failure::No,
                "head {:?} sent {} status {} net {} tls {} body {}",
                String::from_utf8_lossy(&reply.head),
                reply.sent,
                reply.status,
                reply.net,
                reply.tls,
                reply.body.len()
            );
            reply.body.len()
        } else {
            let got = if args[1] == "hand-kept" {
                hand::fetch_kept(&mut slot, &call, Duration::from_secs(600), &never)
            } else {
                hand::fetch(&call, Duration::from_secs(600), &never)
            }
            .unwrap();
            assert_eq!(got.status, 200);
            got.body.len()
        };
        assert_eq!(length, want);
    }
    println!("{}", started.elapsed().as_nanos() / count as u128);
}
