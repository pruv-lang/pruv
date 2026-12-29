use std::io::{Read, Write};
use std::net::TcpListener;

fn main() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut command = [0u8];
        s.read_exact(&mut command).unwrap();
        s.write_all(b"ab").unwrap();
        s.read_exact(&mut command).unwrap();
    });
    assert_eq!(sol::steps("127.0.0.1", port as i64), 0);
    peer.join().unwrap();
    assert!(sol::no_connection());
    println!("readable");
}
