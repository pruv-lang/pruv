use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

// cancels `flag` from another thread after `ms`
fn later(flag: &Arc<pruv_fs::Cancel>, ms: u64) -> std::thread::JoinHandle<()> {
    let flag = flag.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        flag.cancel();
    })
}

fn flag() -> Arc<pruv_fs::Cancel> {
    Arc::new(pruv_fs::new_cancel(-1))
}

// ran at least `ms` and did not hang
fn took(start: Instant, ms: u64) {
    let spent = start.elapsed();
    assert!(spent >= Duration::from_millis(ms) && spent < Duration::from_secs(20), "{spent:?}");
}

// a server that sends `send` to one client; it closes at once, or holds the
// connection open without reading until the client goes away
fn peer(send: &'static [u8], hold: u64) -> (i64, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port() as i64;
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.write_all(send).unwrap();
        std::thread::sleep(Duration::from_millis(hold));
    });
    (port, t)
}

fn connect_retry(port: u16) -> TcpStream {
    for _ in 0..1000 {
        if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no listener on port {port}");
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn drain(mut s: TcpStream) -> Vec<u8> {
    let mut got = Vec::new();
    s.read_to_end(&mut got).unwrap();
    got
}

// Linux drops the SYN while an accept queue is full, so a listener with no
// room left keeps a connect blocked until the flag or the time limit ends it.
#[cfg(target_os = "linux")]
fn blocked_connect(host: &str) {
    use std::os::fd::AsRawFd;
    extern "C" {
        fn listen(fd: i32, backlog: i32) -> i32;
    }
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    assert_eq!(unsafe { listen(l.as_raw_fd(), 0) }, 0);
    let port = l.local_addr().unwrap().port();
    let _queued = TcpStream::connect(("127.0.0.1", port)).unwrap();
    std::thread::sleep(Duration::from_millis(100)); // until it is queued

    let stop = flag();
    let start = Instant::now();
    let c = later(&stop, 200);
    assert_eq!(sol::follow(&stop, host, port as i64, -1), -7, "cancel a blocked connect");
    took(start, 200);
    c.join().unwrap();

    let start = Instant::now();
    assert_eq!(sol::follow(&flag(), host, port as i64, 200), -6, "connect limit");
    took(start, 200);
}

fn main() {
    let host = "127.0.0.1";
    let stop = flag();

    // the success path, by address and through the resolver thread
    for name in [host, "localhost"] {
        let (port, t) = peer(b"stream", 0);
        assert_eq!(sol::follow(&stop, name, port, 5000), 6, "follow {name}");
        t.join().unwrap();
    }
    assert_eq!(sol::follow(&stop, "", 1, -1), -1, "empty host");

    // no time: nothing is waited for
    let (port, _t) = peer(b"", 200);
    assert_eq!(sol::follow(&stop, host, port, 0), -6, "connect with no time");

    // a flag set before the call
    let set = flag();
    set.cancel();
    assert_eq!(sol::follow(&set, host, port, -1), -7, "cancelled before connect");

    #[cfg(target_os = "linux")]
    blocked_connect(host);

    // a silent stream: the stop ends the blocked read
    let (port, t) = peer(b"part", 1500);
    let stop_read = flag();
    let start = Instant::now();
    let c = later(&stop_read, 200);
    assert_eq!(sol::follow(&stop_read, host, port, 5000), -7, "cancel a blocked read");
    took(start, 200);
    c.join().unwrap();
    t.join().unwrap();

    // a peer that does not read: the stop ends the blocked write
    let (port, t) = peer(b"", 1500);
    let stop_write = flag();
    let start = Instant::now();
    let c = later(&stop_write, 300);
    let chunk = vec![7u8; 1 << 20];
    assert_eq!(sol::flood(&stop_write, host, port, &chunk), 7, "cancel a blocked write");
    took(start, 300);
    c.join().unwrap();
    t.join().unwrap();

    // net_set_timeout keeps its per-wait meaning
    let (port, t) = peer(b"", 800);
    let start = Instant::now();
    assert_eq!(sol::quiet(&stop, host, port, 200), 6, "read limit");
    took(start, 200);
    t.join().unwrap();

    // accept: cancelled, out of time, and served; the plain accept that follows
    // blocks until its client arrives each time
    for (first_ms, cancel, client_first, want) in
        [(-1, true, false, 70), (150, false, false, 60), (5000, false, true, 0)]
    {
        let port = free_port();
        let stop = flag();
        let canceller = cancel.then(|| later(&stop, 150));
        let client = std::thread::spawn(move || {
            if client_first {
                assert_eq!(drain(connect_retry(port)), b"hi");
            } else {
                std::thread::sleep(Duration::from_millis(600));
            }
            assert_eq!(drain(connect_retry(port)), b"hi");
        });
        assert_eq!(sol::accepts(&stop, host, port as i64, first_ms), want, "accepts {first_ms}");
        client.join().unwrap();
        if let Some(c) = canceller {
            c.join().unwrap();
        }
    }

    // a limited socket in an event loop
    let (port, t) = peer(b"looped", 0);
    assert_eq!(sol::looped(&stop, host, port), 6, "event loop");
    t.join().unwrap();
    println!("stopped");
}
