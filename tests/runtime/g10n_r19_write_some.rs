use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

const TOTAL: usize = 8 << 20;

// a peer that reads 1 MiB every 200 ms and reports how many bytes of value 0x5a arrived before the end
fn slow_reader() -> (u16, std::thread::JoinHandle<usize>) {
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
    (port, peer)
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
    let data = vec![0x5au8; TOTAL];

    // every byte arrives once, in order, over many partial writes
    let (port, peer) = slow_reader();
    assert_eq!(sol::send_all("127.0.0.1", port as i64, 5000, &data), 0, "send to a slow reader");
    assert_eq!(peer.join().unwrap(), TOTAL);

    // against a peer that reads nothing the write that finds no room ends with error 6 after one limit
    let (port, release, peer) = silent_peer();
    let big = vec![0x5au8; 64 << 20];
    let t0 = Instant::now();
    assert_eq!(sol::send_all("127.0.0.1", port as i64, 300, &big), 6, "stalled write");
    let waited = t0.elapsed();
    assert!(waited >= Duration::from_millis(200), "returned after {:?}: no wait for the timeout", waited);
    assert!(waited < Duration::from_secs(20), "returned after {:?}", waited);
    release.send(()).unwrap();
    peer.join().unwrap();

    // read into the caller's buffer up to EOF
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.write_all(&vec![0x33u8; 200_000]).unwrap();
    });
    let mut buf = vec![0u8; 4096];
    assert_eq!(sol::receive("127.0.0.1", port as i64, 5000, 0x33, &mut buf), 200_000);
    peer.join().unwrap();

    // and a silent peer ends the read with error 6
    let (port, release, peer) = silent_peer();
    let t0 = Instant::now();
    assert_eq!(sol::receive("127.0.0.1", port as i64, 300, 0, &mut buf), -6, "silent read");
    assert!(t0.elapsed() >= Duration::from_millis(200) && t0.elapsed() < Duration::from_secs(20));
    release.send(()).unwrap();
    peer.join().unwrap();
    println!("bounded");
}
