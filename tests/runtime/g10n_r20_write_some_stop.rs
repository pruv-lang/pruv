use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TOTAL: usize = 8 << 20;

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

// a peer that accepts and then neither reads nor writes until it is released
fn silent_peer() -> (u16, Sender<()>, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let (release_tx, release_rx) = channel::<()>();
    let peer = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let _ = release_rx.recv_timeout(Duration::from_secs(60));
        drop(s);
    });
    (port, release_tx, peer)
}

fn main() {
    let host = "127.0.0.1";
    let data = vec![0x5au8; TOTAL];
    let big = vec![0x5au8; 64 << 20];

    // every byte arrives once over many partial writes to a peer that reads 1 MiB every 200 ms
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut b = vec![0u8; 1 << 20];
        let mut total = 0;
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let mut got = 0;
            while got < b.len() {
                match s.read(&mut b[got..]) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got += n,
                }
            }
            assert!(b[..got].iter().all(|&x| x == 0x5a));
            total += got;
            if got < b.len() {
                return total;
            }
        }
    });
    assert_eq!(sol::send_all(&flag(), host, port as i64, 5000, &data), 0, "send to a slow reader");
    assert_eq!(peer.join().unwrap(), TOTAL);

    // against a peer that reads nothing one call ends after the limit
    let (port, release, peer) = silent_peer();
    let t0 = Instant::now();
    assert_eq!(sol::send_all(&flag(), host, port as i64, 300, &big), 6, "stalled write");
    assert!(t0.elapsed() >= Duration::from_millis(200) && t0.elapsed() < Duration::from_secs(20));
    release.send(()).unwrap();
    peer.join().unwrap();

    // without a limit the stop flag ends the blocked write
    let (port, release, peer) = silent_peer();
    let stop = flag();
    let canceller = later(&stop, 300);
    assert_eq!(sol::send_all(&stop, host, port as i64, 0, &big), 7, "cancel a blocked write");
    canceller.join().unwrap();
    release.send(()).unwrap();
    peer.join().unwrap();

    // the same two ends for a read
    let mut buf = vec![0u8; 16];
    let (port, release, peer) = silent_peer();
    assert_eq!(sol::receive_one(&flag(), host, port as i64, 200, &mut buf), -6, "read limit");
    release.send(()).unwrap();
    peer.join().unwrap();
    let (port, release, peer) = silent_peer();
    let stop = flag();
    let canceller = later(&stop, 150);
    assert_eq!(sol::receive_one(&stop, host, port as i64, 0, &mut buf), -7, "cancel a blocked read");
    canceller.join().unwrap();
    release.send(()).unwrap();
    peer.join().unwrap();

    // and the bytes land in the caller's buffer
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"ready").unwrap();
    });
    let n = sol::receive_one(&flag(), host, port as i64, 5000, &mut buf);
    assert!((1..=5).contains(&n), "read {n}");
    assert_eq!(&buf[..n as usize], &b"ready"[..n as usize]);
    peer.join().unwrap();
    println!("bounded");
}
