//! The handle against a rustls server, with the bytes moved in memory.
mod common;

use common::{good, pki, pki_with, Pki, NAME};
use pruv_tls::*;
use rustls::ServerConnection;
use std::io::{Read, Write};

fn client(name: &str, ca: &[u8]) -> Tls {
    let mut err = -1;
    let t = tls_client(name, ca, &mut err).expect("client");
    assert_eq!(err, 0);
    t
}

/// Everything the client has queued, taken `step` bytes at a time.
fn taken(t: &mut Tls, step: usize) -> Vec<u8> {
    let mut out = vec![0; step];
    let mut all = Vec::new();
    loop {
        let n = tls_take(t, &mut out) as usize;
        assert!(n <= step);
        if n == 0 {
            return all;
        }
        all.extend_from_slice(&out[..n]);
    }
}

fn sent(s: &mut ServerConnection) -> Vec<u8> {
    let mut all = Vec::new();
    while s.wants_write() {
        s.write_tls(&mut all).unwrap();
    }
    all
}

/// Moves what the client queued to the server, and returns the plaintext there.
fn to_server(t: &mut Tls, s: &mut ServerConnection) -> Vec<u8> {
    let mut plain = Vec::new();
    let bytes = taken(t, 7);
    let mut rest = &bytes[..];
    while !rest.is_empty() {
        s.read_tls(&mut rest).unwrap();
        // a rejection by the server is not what these tests look at
        let _ = s.process_new_packets();
        let mut buf = [0; 4096];
        while let Ok(n @ 1..) = s.reader().read(&mut buf) {
            plain.extend_from_slice(&buf[..n]);
        }
    }
    plain
}

fn feed_all(t: &mut Tls, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let used = tls_feed(t, bytes);
        assert!(0 <= used && used as usize <= bytes.len());
        if used == 0 {
            return;
        }
        bytes = &bytes[used as usize..];
    }
}

fn handshake(t: &mut Tls, s: &mut ServerConnection) {
    for _ in 0..16 {
        to_server(t, s);
        feed_all(t, &sent(s));
        if tls_error(t) != 0 || !tls_handshaking(t) && !s.is_handshaking() {
            return;
        }
    }
    panic!("handshake did not finish");
}

fn connected(p: &Pki) -> (Tls, ServerConnection) {
    let mut t = client(NAME, &p.ca);
    let mut s = ServerConnection::new(p.server.clone()).unwrap();
    handshake(&mut t, &mut s);
    assert_eq!(tls_error(&t), 0);
    assert!(!tls_handshaking(&t));
    (t, s)
}

#[test]
fn request_reply_and_clean_end() {
    let p = good();
    let mut t = client(NAME, &p.ca);
    let mut pin = [0u8; 40];
    assert!(!tls_peer_sha256(&t, &mut pin));
    // an empty input is not the end of the stream
    assert_eq!(tls_feed(&mut t, &[]), 0);
    let mut s = ServerConnection::new(p.server.clone()).unwrap();
    handshake(&mut t, &mut s);
    assert_eq!(tls_error(&t), 0);

    assert!(tls_peer_sha256(&t, &mut pin));
    let want = ring::digest::digest(&ring::digest::SHA256, &p.leaf);
    assert_eq!(&pin[..32], want.as_ref());
    assert_eq!(&pin[32..], [0; 8]);
    assert!(!tls_peer_sha256(&t, &mut pin[..31]));

    assert_eq!(tls_write(&mut t, b"ping"), 4);
    assert_eq!(to_server(&mut t, &mut s), b"ping");

    s.writer().write_all(b"pong").unwrap();
    s.send_close_notify();
    feed_all(&mut t, &sent(&mut s));
    let mut out = [0; 6];
    // no room and out-of-range offsets read nothing
    assert_eq!(tls_read(&mut t, &mut out, 6), 0);
    assert_eq!(tls_read(&mut t, &mut out, 7), 0);
    assert_eq!(tls_read(&mut t, &mut out, -1), 0);
    assert_eq!(tls_read(&mut t, &mut out[..3], 0), 3);
    assert_eq!(tls_read(&mut t, &mut out, 3), 1);
    assert_eq!(&out[..4], b"pong");
    assert_eq!(tls_read(&mut t, &mut out, 4), -1);
    assert_eq!(tls_error(&t), 0);
    tls_feed_end(&mut t);
    assert_eq!(tls_read(&mut t, &mut out, 0), -1);

    tls_close(&mut t);
    assert!(!taken(&mut t, 64).is_empty());
}

#[test]
fn large_data_moves_in_parts() {
    let p = good();
    let (mut t, mut s) = connected(&p);
    let data: Vec<u8> = (0..1_000_000u32).map(|i| i as u8).collect();

    let mut at = 0;
    let mut received = Vec::new();
    let mut partial = false;
    while received.len() < data.len() {
        let n = tls_write(&mut t, &data[at..]) as usize;
        partial |= n < data.len() - at;
        at += n;
        received.extend(to_server(&mut t, &mut s));
    }
    assert!(partial);
    assert!(received == data);

    // the server's side of it, fed without reading until the handle stops taking
    s.set_buffer_limit(None);
    s.writer().write_all(&data).unwrap();
    s.send_close_notify();
    let wire = sent(&mut s);
    let mut fed = 0;
    let mut back = vec![0; data.len()];
    let mut got = 0;
    let mut stalled = false;
    loop {
        while fed < wire.len() {
            let used = tls_feed(&mut t, &wire[fed..]) as usize;
            if used == 0 {
                stalled = true;
                break;
            }
            fed += used;
        }
        let n = tls_read(&mut t, &mut back, got as i64);
        if n == -1 || got == back.len() {
            break;
        }
        assert!(n >= 0);
        got += n as usize;
    }
    assert!(stalled);
    assert!(back == data);
    assert_eq!(tls_error(&t), 0);
}

fn rejected(name: &str, ca: &[u8], p: &Pki) -> i64 {
    let mut t = client(name, ca);
    let mut s = ServerConnection::new(p.server.clone()).unwrap();
    handshake(&mut t, &mut s);
    assert!(tls_handshaking(&t));
    assert_eq!(tls_write(&mut t, b"secret"), 0);
    let mut out = [0; 8];
    assert_eq!(tls_read(&mut t, &mut out, 0), -2);
    assert!(!tls_peer_sha256(&t, &mut [0; 32]));
    // the alert for the server
    assert!(!taken(&mut t, 64).is_empty());
    tls_error(&t)
}

#[test]
fn bad_certificates() {
    let p = good();
    assert_eq!(rejected("other.test", &p.ca, &p), 4);
    assert_eq!(rejected("127.0.0.1", &p.ca, &p), 4);
    assert_eq!(rejected(NAME, &good().ca, &p), 3);
    assert_eq!(rejected(NAME, &[], &p), 3);
    for years in [(2000, 2001), (2998, 2999)] {
        let p = pki(years);
        assert_eq!(rejected(NAME, &p.ca, &p), 5);
    }
}

#[test]
fn truncated_stream() {
    let p = good();
    let (mut t, mut s) = connected(&p);
    s.writer().write_all(b"half").unwrap();
    feed_all(&mut t, &sent(&mut s));
    tls_feed_end(&mut t);
    assert_eq!(tls_feed(&mut t, b"more"), 0);
    let mut out = [0; 8];
    assert_eq!(tls_read(&mut t, &mut out, 0), 4);
    assert_eq!(tls_read(&mut t, &mut out, 4), -2);
    assert_eq!(tls_error(&t), 8);

    // the end during the handshake
    let mut t = client(NAME, &p.ca);
    assert_eq!(tls_read(&mut t, &mut out, 0), 0);
    tls_feed_end(&mut t);
    assert_eq!(tls_read(&mut t, &mut out, 0), -2);
    assert_eq!(tls_error(&t), 8);
}

#[test]
fn garbage() {
    let mut t = client(NAME, &[]);
    assert!(!taken(&mut t, 4096).is_empty());
    feed_all(&mut t, b"HTTP/1.1 400 Bad Request\r\n\r\n");
    assert_eq!(tls_error(&t), 7);
    assert_eq!(tls_feed(&mut t, b"x"), 0);
}

#[test]
fn tls12_clean_end_and_truncation() {
    let p = pki_with((2000, 2999), &[&rustls::version::TLS12]);
    for (clean, end, error) in [(true, -1, 0), (false, -2, 8)] {
        let (mut t, mut s) = connected(&p);
        assert_eq!(s.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_2));
        s.writer().write_all(b"pong").unwrap();
        if clean {
            s.send_close_notify();
        }
        feed_all(&mut t, &sent(&mut s));
        tls_feed_end(&mut t);
        let mut out = [0; 8];
        assert_eq!(tls_read(&mut t, &mut out, 0), 4);
        assert_eq!(&out[..4], b"pong");
        assert_eq!(tls_read(&mut t, &mut out, 0), end);
        assert_eq!(tls_error(&t), error);
    }
}

#[test]
fn alert_from_the_peer() {
    // fatal handshake_failure, and a fatal close_notify before the handshake is done
    for description in [40, 0] {
        let mut t = client(NAME, &[]);
        assert!(!taken(&mut t, 4096).is_empty());
        feed_all(&mut t, &[21, 3, 3, 0, 2, 2, description]);
        assert_eq!(tls_error(&t), 9);
    }
}

#[test]
fn unusable_extra_certificates_are_skipped() {
    let p = good();
    // DER that rustls rejects, and a block that is not base64
    for bad in [
        &b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n"[..],
        b"-----BEGIN CERTIFICATE-----\n%%%%\n-----END CERTIFICATE-----\n",
    ] {
        for ca in [[bad, &p.ca].concat(), [&p.ca, bad].concat()] {
            let mut t = client(NAME, &ca);
            let mut s = ServerConnection::new(p.server.clone()).unwrap();
            handshake(&mut t, &mut s);
            assert_eq!(tls_error(&t), 0);
            assert!(!tls_handshaking(&t));
        }
    }
    // a block cut off before its END line takes the next one with it, not an earlier one
    let cut = &b"-----BEGIN CERTIFICATE-----\nAAAA\n"[..];
    let mut err = 0;
    assert!(tls_client(NAME, &[cut, &p.ca].concat(), &mut err).is_none());
    assert_eq!(err, 2);
    client(NAME, &[&p.ca, cut].concat());
}

#[test]
fn bad_arguments() {
    let mut err = 0;
    for name in ["", "bad name", "a..b"] {
        assert!(tls_client(name, &[], &mut err).is_none());
        assert_eq!(err, 1);
    }
    for ca in [
        &b"not a certificate"[..],
        b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n",
        b"-----BEGIN CERTIFICATE-----\n%%%%\n-----END CERTIFICATE-----\n",
    ] {
        err = 0;
        assert!(tls_client(NAME, ca, &mut err).is_none());
        assert_eq!(err, 2);
    }
}
