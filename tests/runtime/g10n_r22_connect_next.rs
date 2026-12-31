// The addresses are given as a list (test hook connect_list), all on the loopback: "full" is a listener whose accept
// queue has no room, so a SYN to it gets no answer (Windows answers with a reset and retries for about 2 s).
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

const V4: &str = "127.0.0.1";
// no listener can be bound to it on macOS, where a SYN to it is dropped already
const V4B: &str = "127.0.0.2";
const V6: &str = "::1";

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Full,
    Open,
    Closed,
}

struct Net {
    port: i64,
    _listeners: Vec<TcpListener>,
    _queued: Vec<TcpStream>,
}

fn silent(addr: SocketAddr, queued: &mut Vec<TcpStream>) {
    for _ in 0..2000 {
        match TcpStream::connect_timeout(&addr, Duration::from_millis(700)) {
            Ok(s) => queued.push(s),
            Err(e) => {
                assert_eq!(e.kind(), std::io::ErrorKind::TimedOut, "{addr} answers");
                return;
            }
        }
    }
    panic!("the queue of {addr} never filled");
}

// one port on several loopback addresses
fn net(roles: &[(&str, Role)]) -> Net {
    'port: for _ in 0..100 {
        let port = TcpListener::bind((V4, 0)).unwrap().local_addr().unwrap().port();
        let mut listeners = Vec::new();
        let mut full = Vec::new();
        for &(ip, role) in roles {
            let addr = SocketAddr::new(ip.parse::<IpAddr>().unwrap(), port);
            if role != Role::Closed {
                match TcpListener::bind(addr) {
                    Ok(l) => listeners.push(l),
                    Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => continue 'port,
                    Err(e) => assert!(ip == V4B && role == Role::Full, "bind {addr}: {e}"),
                }
            }
            if role == Role::Full {
                #[cfg(unix)]
                if ip != V4B || listeners.last().is_some_and(|l| l.local_addr().unwrap() == addr) {
                    extern "C" {
                        fn listen(fd: i32, backlog: i32) -> i32;
                    }
                    let fd = std::os::fd::AsRawFd::as_raw_fd(listeners.last().unwrap());
                    assert_eq!(unsafe { listen(fd, 1) }, 0);
                }
                full.push(addr);
            }
        }
        let mut queued = Vec::new();
        for addr in full {
            silent(addr, &mut queued);
        }
        return Net { port: port as i64, _listeners: listeners, _queued: queued };
    }
    panic!("no port is free on every address");
}

fn flag() -> Arc<pruv_fs::Cancel> {
    Arc::new(pruv_fs::new_cancel(-1))
}

// the error of one connect and how long it took
fn reach(n: &Net, hosts: &[&str], limit: i64) -> (i64, Duration) {
    let start = Instant::now();
    let got = sol::reach(&flag(), &hosts.join(","), n.port, limit);
    (got, start.elapsed())
}

const DELAY: Duration = Duration::from_millis(500);
// the clock of deadlines on Windows moves in steps of one system tick
const TICK: Duration = Duration::from_millis(50);

fn main() {
    // the first address is silent, the second answers: well within the limit
    for (first, second) in [(V6, V4), (V4, V6)] {
        let n = net(&[(first, Role::Full), (second, Role::Open)]);
        let (got, spent) = reach(&n, &[first, second], 1500);
        assert_eq!(got, 0, "{first} is silent");
        assert!(spent >= DELAY - TICK && spent < Duration::from_millis(1500), "{spent:?}");
        // a limit shorter than the delay ends the whole connect
        let (got, spent) = reach(&n, &[first, second], 200);
        assert!(got == 6 && spent >= Duration::from_millis(200) - TICK && spent < DELAY, "{got} {spent:?}");
    }

    // the families take turns: the second address tried is the IPv6 one, not the next of the list
    let n = net(&[(V4, Role::Full), (V4B, Role::Full), (V6, Role::Open)]);
    let (got, spent) = reach(&n, &[V4, V4B, V6], 5000);
    assert_eq!(got, 0, "interleaved");
    assert!(spent >= DELAY - TICK && spent < 2 * DELAY, "{spent:?}");

    // a refusal moves on, and the last address is the one that answers
    let n = net(&[(V6, Role::Closed), (V4, Role::Open)]);
    let (got, spent) = reach(&n, &[V6, V4], 10000);
    assert_eq!(got, 0, "refused first");
    // Windows retries a refused connect before it reports it
    assert!(cfg!(windows) || spent < DELAY, "{spent:?}");

    // the last address has all the time that is left
    let n = net(&[(V6, Role::Full), (V4, Role::Full)]);
    let (got, spent) = reach(&n, &[V6, V4], 1500);
    assert!(got == 6 && spent >= Duration::from_millis(1500) - TICK, "{got} {spent:?}");
    // and so has a single one, also when the list repeats it
    let (got, spent) = reach(&n, &[V6, V6], 900);
    assert!(got == 6 && spent >= Duration::from_millis(900) - TICK, "{got} {spent:?}");

    // the stop flag ends the first attempt and the one after it
    for ms in [200, 800] {
        let stop = flag();
        let other = stop.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            other.cancel();
        });
        let start = Instant::now();
        assert_eq!(sol::reach(&stop, "::1,127.0.0.1", n.port, -1), 7, "cancel at {ms}");
        let spent = start.elapsed();
        assert!(spent >= Duration::from_millis(ms) - TICK && spent < Duration::from_secs(20), "{spent:?}");
        canceller.join().unwrap();
    }

    // the last address refuses after a silent one: the connect failed, it did not time out
    let n = net(&[(V6, Role::Full), (V4, Role::Closed)]);
    // a repeated address is not tried again: the refusing one stays the last
    assert_eq!(reach(&n, &[V6, V6, V4], 10000).0, 2, "silent then refused");
    println!("moved on");
}
