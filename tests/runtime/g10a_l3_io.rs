use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

// one accepted connection handled by `f` on a thread
fn served(f: impl FnOnce(TcpStream) + Send + 'static) -> (i64, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port() as i64;
    (port, std::thread::spawn(move || f(l.accept().unwrap().0)))
}

#[cfg(unix)]
fn me() -> i64 {
    unsafe extern "C" { fn getuid() -> u32; }
    unsafe { getuid() as i64 }
}
#[cfg(windows)]
fn me() -> i64 { -1 }

fn main() {
    let data: Vec<u8> = (0..16_000_000usize).map(|i| (i % 251) as u8).collect();

    let want = data[..100_000].to_vec();
    let (port, h) = served(move |mut s| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let mut got = Vec::new();
        s.read_to_end(&mut got).unwrap();
        assert!(got.len() == 160 * want.len() && got.chunks(want.len()).all(|c| c == want), "partial writes lost or repeated bytes: {} of {}", got.len(), 160 * want.len());
    });
    assert_eq!(sol::send_all(port, &data[..100_000], 160), 1, "ev_write_some");
    h.join().unwrap();

    let (port, h) = served(|s| drop(s));
    assert_eq!(sol::broken(port, &data[..65536]), 1, "failed write");
    h.join().unwrap();

    let (port, h) = served(|mut s| s.write_all(&[7u8; 1000]).unwrap());
    assert_eq!(sol::paused(port), 1000, "paused slot");
    h.join().unwrap();

    let (port, h) = served(|mut s| {
        s.write_all(&[7u8; 1000]).unwrap();
        s.read_to_end(&mut Vec::new()).unwrap();
    });
    assert_eq!(sol::resumed(port), 1000, "reading switched on while waiting for room");
    h.join().unwrap();

    let (port, h) = served(|mut s| {
        s.shutdown(std::net::Shutdown::Write).unwrap();
        s.read_to_end(&mut Vec::new()).unwrap();
    });
    assert_eq!(sol::ended(port), 1, "the end while writable");
    h.join().unwrap();

    let (port, h) = served(|_| {});
    assert_eq!(sol::tcp_uid(port), -1, "tcp peer uid");
    h.join().unwrap();

    #[cfg(unix)]
    let names = ["a.sock".to_string(), "b.sock".to_string(), "none.sock".to_string(), "c.sock".to_string()];
    #[cfg(windows)]
    let names = ["a", "b", "none", "c"].map(|n| format!(r"\\.\pipe\pruv-l3-{}-{}", std::process::id(), n));
    assert_eq!(sol::served(&names[0], b"over a local socket"), me(), "loop over a local socket");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&names[0]).unwrap().permissions().mode() & 0o777, 0o600, "socket mode");
        assert_eq!(sol::listen_error(&names[0]), 2, "an existing path");
    }
    assert_eq!(sol::blocking(&names[1]), 5, "blocking operations over a local socket");
    #[cfg(windows)]
    assert_eq!(sol::listen_error(&names[0]), 0, "a closed listener frees the pipe name");
    assert_eq!(sol::taken(&names[3]), 2, "a path in use");
    assert_eq!(sol::listen_error(""), 1, "an empty path");
    assert_eq!(sol::connect_error(&names[2]), 2, "nothing listens");
    assert_eq!(sol::connect_error(""), 1, "an empty path");
    #[cfg(windows)]
    {
        assert_eq!(sol::listen_error("not-a-pipe"), 1, "not a pipe name");
        assert_eq!(sol::connect_error("not-a-pipe"), 1, "not a pipe name");
    }

    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    assert_eq!(sol::echo(&child, &data[..4_000_000]), 1, "ev_proc_write_some");
    assert_eq!(sol::held(&child, b"held back"), 1, "paused process slot");
    let file = format!("taken-{}.bin", std::process::id());
    assert_eq!(sol::counted(&child, &file, &data[..1000]), 1000, "ev_proc_write_some before a wait");
    assert!(std::fs::read(&file).unwrap() == data[..1000], "counted bytes lost");
    std::fs::remove_file(&file).unwrap();
    assert_eq!(sol::PRUV_ASYNC_THREADS.load(std::sync::atomic::Ordering::SeqCst), 0);
    println!("async runtime ok");
}
