// pkgs/ws: the RFC 6455 and RFC 7692 examples, every split point, refused frames, a zip bomb, the send queue,
// the send policy and the upgrade.
const MAX: i64 = 8 << 20;

#[derive(Debug, PartialEq, Clone)]
enum Ev {
    Msg(i64, Vec<u8>),
    Ctl(i64, Vec<u8>),
    Bad(i64),
    End(usize, i64),
}

fn events(raw: &[i64]) -> Vec<Ev> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let (kind, a, b) = (raw[i], raw[i + 1], raw[i + 2]);
        i += 3;
        match kind {
            1 | 2 => {
                let data: Vec<u8> = raw[i..i + b as usize].iter().map(|&x| x as u8).collect();
                i += b as usize;
                out.push(if kind == 1 { Ev::Msg(a, data) } else { Ev::Ctl(a, data) });
            }
            3 => out.push(Ev::Bad(a)),
            _ => out.push(Ev::End(a as usize, b)),
        }
    }
    out
}

fn recv(input: &[u8], max: i64, deflate: bool, masked: bool, first: i64, step: i64) -> Vec<Ev> {
    events(&sol::receive(input, max, deflate, masked, first, step).to_vec())
}

fn whole(input: &[u8], deflate: bool, masked: bool) -> Vec<Ev> {
    recv(input, MAX, deflate, masked, input.len().max(1) as i64, 1)
}

// The same events whether the stream arrives whole, in two parts cut anywhere, or byte by byte.
fn splits(input: &[u8], deflate: bool, masked: bool) -> Vec<Ev> {
    let all = whole(input, deflate, masked);
    for k in 1..input.len() {
        assert_eq!(recv(input, MAX, deflate, masked, k as i64, 1 << 20), all, "cut at {k} of {input:02x?}");
    }
    assert_eq!(recv(input, MAX, deflate, masked, 1, 1), all, "byte by byte {input:02x?}");
    all
}

fn text(s: &str) -> Ev {
    Ev::Msg(1, s.as_bytes().to_vec())
}

const KEY: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];

// A client frame with first byte `b0`.
fn masked(b0: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![b0];
    let n = payload.len();
    if n < 126 {
        f.push(0x80 | n as u8);
    } else if n <= 65535 {
        f.push(0x80 | 126);
        f.extend((n as u16).to_be_bytes());
    } else {
        f.push(0x80 | 127);
        f.extend((n as u64).to_be_bytes());
    }
    f.extend(KEY);
    f.extend(payload.iter().enumerate().map(|(i, b)| b ^ KEY[i % 4]));
    f
}

fn rfc6455() {
    let hello = [0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f];
    assert_eq!(splits(&hello, false, false), [text("Hello"), Ev::End(7, 0)]);
    let hello_masked = [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
    assert_eq!(splits(&hello_masked, false, true), [text("Hello"), Ev::End(11, 0)]);
    assert_eq!(masked(0x81, b"Hello"), hello_masked);
    let fragments = [0x01, 0x03, 0x48, 0x65, 0x6c, 0x80, 0x02, 0x6c, 0x6f];
    assert_eq!(splits(&fragments, false, false), [text("Hello"), Ev::End(9, 0)]);
    let ping = [0x89, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f];
    assert_eq!(splits(&ping, false, false), [Ev::Ctl(9, b"Hello".to_vec()), Ev::End(7, 0)]);
    let pong = [0x8a, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
    assert_eq!(splits(&pong, false, true), [Ev::Ctl(10, b"Hello".to_vec()), Ev::End(11, 0)]);
    for n in [125usize, 126, 256, 65535, 65536] {
        let payload: Vec<u8> = (0..n).map(|i| (i * 7) as u8).collect();
        let server = sol::frame(2, true, false, &payload, false, 0).to_vec();
        assert_eq!(whole(&server, false, false), [Ev::Msg(2, payload.clone()), Ev::End(server.len(), 0)]);
        let client = sol::frame(2, true, false, &payload, true, 0x37fa213d).to_vec();
        assert_eq!(client, masked(0x82, &payload));
        assert_eq!(whole(&client, false, true), [Ev::Msg(2, payload.clone()), Ev::End(client.len(), 0)]);
    }
    assert_eq!(&sol::frame(2, true, false, &[0; 256], false, 0)[..4], [0x82, 0x7e, 0x01, 0x00]);
    assert_eq!(&sol::frame(2, true, false, &[0; 65536], false, 0)[..10], [0x82, 0x7f, 0, 0, 0, 0, 0, 1, 0, 0]);
    // a control frame inside a fragmented message, a close with a reason, an empty message
    let mut s = masked(0x02, b"ab");
    s.extend(masked(0x89, b"p"));
    s.extend(masked(0x00, b""));
    s.extend(masked(0x80, b"cd"));
    s.extend(masked(0x81, b""));
    s.extend(masked(0x88, b"\x03\xe8bye"));
    assert_eq!(
        splits(&s, false, true),
        [Ev::Ctl(9, b"p".to_vec()), Ev::Msg(2, b"abcd".to_vec()), text(""), Ev::Ctl(8, b"\x03\xe8bye".to_vec()),
         Ev::End(s.len(), 0)]
    );
    // a UTF-8 character split between fragments
    let e = "é€😀".as_bytes();
    for k in 0..=e.len() {
        let mut s = masked(0x01, &e[..k]);
        s.extend(masked(0x80, &e[k..]));
        assert_eq!(whole(&s, false, true)[0], text("é€😀"), "cut {k}");
    }
    assert_eq!(whole(&masked(0x88, b""), false, true)[0], Ev::Ctl(8, vec![]));
}

// RFC 7692, 7.2.3
fn rfc7692() {
    let one = [0xc1, 0x07, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
    assert_eq!(splits(&one, true, false), [text("Hello"), Ev::End(9, 0)]);
    let fragmented = [0x41, 0x03, 0xf2, 0x48, 0xcd, 0x80, 0x04, 0xc9, 0xc9, 0x07, 0x00];
    assert_eq!(splits(&fragmented, true, false), [text("Hello"), Ev::End(11, 0)]);
    // context takeover: the second message refers back into the first
    let mut two = one.to_vec();
    two.extend([0xc1, 0x05, 0xf2, 0x00, 0x11, 0x00, 0x00]);
    assert_eq!(splits(&two, true, false), [text("Hello"), text("Hello"), Ev::End(16, 0)]);
    let stored = [0xc1, 0x0b, 0x00, 0x05, 0x00, 0xfa, 0xff, 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x00];
    assert_eq!(splits(&stored, true, false), [text("Hello"), Ev::End(13, 0)]);
    // a block with BFINAL set, then the same message again against the same window
    let bfinal = [0xc1, 0x08, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00];
    assert_eq!(splits(&bfinal, true, false), [text("Hello"), Ev::End(10, 0)]);
    let mut after = bfinal.to_vec();
    after.extend([0xc1, 0x05, 0xf2, 0x00, 0x11, 0x00, 0x00]);
    assert_eq!(splits(&after, true, false), [text("Hello"), text("Hello"), Ev::End(17, 0)]);
    let blocks = [0xc1, 0x0d, 0xf2, 0x48, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff, 0xca, 0xc9, 0xc9, 0x07, 0x00];
    assert_eq!(splits(&blocks, true, false), [text("Hello"), Ev::End(15, 0)]);
    // an uncompressed message on a compressed connection
    assert_eq!(splits(&masked(0x81, b"plain"), true, true)[0], text("plain"));
    // a control frame between the fragments of a compressed message
    let mut s = masked(0x41, &[0xf2, 0x48, 0xcd]);
    s.extend(masked(0x89, b"x"));
    s.extend(masked(0x80, &[0xc9, 0xc9, 0x07, 0x00]));
    assert_eq!(splits(&s, true, true)[..2], [Ev::Ctl(9, b"x".to_vec()), text("Hello")]);
}

fn refused(input: &[u8], code: i64, deflate: bool) {
    let got = splits(input, deflate, true);
    assert_eq!(got.last(), Some(&Ev::Bad(code)), "{input:02x?}: {got:?}");
}

fn malformed() {
    refused(&[0x81, 0x00], 1002, false); // unmasked client frame
    assert_eq!(whole(&masked(0x81, b""), false, false), [Ev::Bad(1002)]); // masked server frame
    for b0 in [0xa1u8, 0x91, 0xc1, 0x83, 0x87, 0x8b, 0x8f, 0x80, 0x00, 0x09, 0x0a, 0x08, 0xc9] {
        refused(&masked(b0, b"x"), 1002, false);
    }
    for b0 in [0xa1u8, 0x91, 0xc9, 0xc0] {
        refused(&masked(b0, b"x"), 1002, true);
    }
    refused(&masked(0x89, &[0; 126]), 1002, false);
    assert_eq!(whole(&masked(0x89, &[1; 125]), false, true)[0], Ev::Ctl(9, vec![1; 125]));
    // a new message while one is open, and RSV1 on a continuation
    let mut s = masked(0x01, b"a");
    s.extend(masked(0x81, b"b"));
    refused(&s, 1002, false);
    let mut s = masked(0x41, &[0xf2, 0x48, 0xcd]);
    s.extend(masked(0xc0, &[0xc9, 0xc9, 0x07, 0x00]));
    refused(&s, 1002, true);
    // a 64-bit length with the top bit set
    refused(&[0x82, 0xff, 0x80, 0, 0, 0, 0, 0, 0, 0], 1002, false);
    // too big is refused from the header alone
    refused(&[0x82, 0xff, 0, 0, 0, 0, 0, 0x80, 0, 1], 1009, false);
    assert_eq!(recv(&masked(0x82, b"12345"), 4, false, true, 64, 1), [Ev::Bad(1009)]);
    let mut s = masked(0x02, b"123");
    s.extend(masked(0x80, b"45"));
    assert_eq!(recv(&s, 4, false, true, 64, 1), [Ev::Bad(1009)]);
    assert_eq!(recv(&s, 5, false, true, 64, 1)[0], Ev::Msg(2, b"12345".to_vec()));
    // text that is not UTF-8
    for bad in [&[0x80u8][..], &[0xc0, 0xaf], &[0xed, 0xa0, 0x80], &[0xf4, 0x90, 0x80, 0x80], &[0xe2, 0x82]] {
        refused(&masked(0x81, bad), 1007, false);
        let mut s = masked(0x01, b"ok");
        s.extend(masked(0x80, bad));
        refused(&s, 1007, false);
        assert_eq!(whole(&masked(0x82, bad), false, true)[0], Ev::Msg(2, bad.to_vec()));
    }
    // close payloads
    refused(&masked(0x88, b"\x03"), 1002, false);
    for code in [0u16, 999, 1004, 1005, 1006, 1015, 1016, 2999, 5000, 65535] {
        refused(&masked(0x88, &code.to_be_bytes()), 1002, false);
    }
    for code in [1000u16, 1001, 1002, 1003, 1007, 1011, 1014, 3000, 4999] {
        assert_eq!(whole(&masked(0x88, &code.to_be_bytes()), false, true)[0], Ev::Ctl(8, code.to_be_bytes().to_vec()));
    }
    refused(&masked(0x88, &[0x03, 0xe8, 0xff]), 1007, false);
    // broken compressed data, and a message cut in the middle of a block
    refused(&masked(0xc2, &[0x06, 0x00]), 1007, true);
    refused(&masked(0xc2, &[0xf2, 0x48]), 1007, true);
    // nothing is taken after a Close, not even a second one
    for more in [masked(0x81, b"x"), masked(0x89, b""), masked(0x88, b"")] {
        let mut s = masked(0x88, b"\x03\xe8");
        s.extend(&more);
        assert_eq!(splits(&s, false, true), [Ev::Ctl(8, vec![3, 0xe8]), Ev::Bad(1002)]);
    }
}

// What the writer puts in the first byte, and what it refuses to write.
fn writer() {
    let first = |op, fin, rsv1, n: usize| sol::frame(op, fin, rsv1, &vec![0; n], false, 0).to_vec().first().copied();
    assert_eq!(first(2, false, false, 1), Some(0x02));
    assert_eq!(first(1, false, true, 1), Some(0x41));
    assert_eq!(first(0, false, false, 1), Some(0x00));
    assert_eq!(first(0, true, false, 1), Some(0x80));
    assert_eq!(first(2, true, true, 1), Some(0xc2));
    assert_eq!(first(8, true, false, 125), Some(0x88));
    for (op, fin, rsv1, n) in [(0, true, true, 1), (9, false, false, 1), (9, true, true, 1), (8, true, false, 126),
                               (3, true, false, 1), (11, true, false, 1)] {
        assert_eq!(first(op, fin, rsv1, n), None, "{op} {fin} {rsv1} {n}");
    }
}

// Bytes of a fixed-Huffman stream of `n` zeros, ending in a sync flush without its last four bytes.
fn zeros(n: usize) -> Vec<u8> {
    let (mut out, mut hold, mut bits) = (Vec::new(), 0u64, 0u32);
    let mut put = |v: u64, len: u32, out: &mut Vec<u8>| {
        hold |= v << bits;
        bits += len;
        while bits >= 8 {
            out.push(hold as u8);
            hold >>= 8;
            bits -= 8;
        }
    };
    put(0b010, 3, &mut out); // a fixed block, not the last
    put(0x0c, 8, &mut out); // literal 0: code 00110000, sent from its top bit
    for _ in 0..(n - 1) / 258 {
        put(0b10100011, 8, &mut out); // length 258: code 11000101
        put(0, 5, &mut out); // distance 1
    }
    for _ in 0..(n - 1) % 258 {
        put(0x0c, 8, &mut out);
    }
    put(0, 7, &mut out); // end of block
    put(0, 3, &mut out); // the empty stored block of the flush
    put(0, 7, &mut out);
    out
}

fn bomb() {
    let small = zeros(100_000);
    assert_eq!(whole(&masked(0xc2, &small), true, true)[0], Ev::Msg(2, vec![0; 100_000]));
    assert_eq!(recv(&masked(0xc2, &small), 100_000, true, true, 1 << 20, 1)[0], Ev::Msg(2, vec![0; 100_000]));
    assert_eq!(recv(&masked(0xc2, &small), 99_999, true, true, 1 << 20, 1), [Ev::Bad(1009)]);
    // 1 GiB of zeros in about 5 MiB
    let big = masked(0xc2, &zeros(1 << 30));
    assert!(big.len() < MAX as usize);
    let t = std::time::Instant::now();
    assert_eq!(whole(&big, true, true), [Ev::Bad(1009)]);
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    // the limit holds over fragments too
    let mut s = masked(0x42, &small[..small.len() / 2]);
    s.extend(masked(0x80, &small[small.len() / 2..]));
    assert_eq!(recv(&s, 99_999, true, true, 1 << 20, 1), [Ev::Bad(1009)]);
    assert_eq!(recv(&s, 100_000, true, true, 1 << 20, 1)[0], Ev::Msg(2, vec![0; 100_000]));
    // tens of thousands of one-byte fragments of 8 MiB of zeros cost no more than the message
    let packed = zeros(MAX as usize);
    let mut s = Vec::new();
    for (i, b) in packed.iter().enumerate() {
        let op = if i == 0 { 0x42 } else if i + 1 == packed.len() { 0x80 } else { 0x00 };
        s.extend(masked(op, &[*b]));
    }
    assert!(packed.len() > 50_000);
    let one = masked(0xc2, &packed);
    let t = std::time::Instant::now();
    assert_eq!(whole(&one, true, true)[0], Ev::Msg(2, vec![0; MAX as usize]));
    let base = t.elapsed();
    let t = std::time::Instant::now();
    assert_eq!(whole(&s, true, true)[0], Ev::Msg(2, vec![0; MAX as usize]));
    assert!(t.elapsed() < base * 10 + std::time::Duration::from_millis(300), "{:?} against {base:?}", t.elapsed());
}

// (accepted, queued) per command, and everything written to the socket.
fn send(script: &[(i64, i64, i64)], data: &[u8], cap: i64, deflate: bool, reset: bool) -> (Vec<(bool, i64)>, Vec<u8>) {
    let flat: Vec<i64> = script.iter().flat_map(|&(a, b, c)| [a, b, c]).collect();
    let r = sol::send(&flat, data, cap, deflate, reset).to_vec();
    let k = r[0] as usize;
    let res = (0..k).map(|i| (r[1 + 2 * i] == 1, r[2 + 2 * i])).collect();
    (res, r[1 + 2 * k..].iter().map(|&x| x as u8).collect())
}

fn queue() {
    // cap: a refused frame leaves the queue as it was
    let data = [7u8; 64];
    let (r, wire) = send(&[(0, 2, 6), (0, 2, 1), (0, 2, 0), (1, 3, 0), (0, 2, 1), (0, 9, 2)], &data, 10, false, false);
    assert_eq!(r, [(true, 8), (false, 8), (true, 10), (false, 7), (true, 10), (false, 10)]);
    assert_eq!(wire, [0x82, 6, 7, 7, 7, 7, 7, 7, 0x82, 0, 0x82, 1, 7]);
    assert_eq!(send(&[(0, 1, 0)], &data, 0, false, false).0, [(false, 0)]);
    // many frames through a queue that is drained in pieces
    let data: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
    let mut script = Vec::new();
    for _ in 0..200 {
        script.extend([(0, 2, 5000), (1, 3001, 0)]);
    }
    let (r, wire) = send(&script, &data, 1 << 20, false, false);
    assert!(r.iter().step_by(2).all(|x| x.0));
    let got = whole(&wire, false, false);
    for (i, e) in got[..200].iter().enumerate() {
        assert_eq!(e, &Ev::Msg(2, data[i * 5000..(i + 1) * 5000].to_vec()), "message {i}");
    }
    // compression: from 1024 bytes on, control frames never, context kept unless asked not to
    let line: Vec<u8> = b"the quick brown fox jumps over the lazy dog. ".iter().cycle().take(1023).copied().collect();
    let (_, wire) = send(&[(0, 1, 1023)], &line, 1 << 20, true, false);
    assert_eq!(wire[0], 0x81);
    let mut twice = line.clone();
    twice.push(b'!');
    twice.extend_from_within(..);
    let (_, kept) = send(&[(0, 1, 1024), (0, 1, 1024)], &twice, 1 << 20, true, false);
    let (_, reset) = send(&[(0, 1, 1024), (0, 1, 1024)], &twice, 1 << 20, true, true);
    assert_eq!(kept[0], 0xc1);
    assert!(kept.len() < reset.len(), "{} {}", kept.len(), reset.len());
    for wire in [&kept, &reset] {
        assert_eq!(whole(wire, true, false)[..2], [Ev::Msg(1, twice[..1024].to_vec()), Ev::Msg(1, twice[1024..].to_vec())]);
    }
    // a compressed frame the cap refuses must not leave the compressor ahead of the peer
    let (r, wire) = send(&[(0, 1, 1024), (1, 1 << 20, 0), (0, 1, 1024)], &twice, 30, true, false);
    assert_eq!((r[0].0, r[2].0, wire.len()), (false, false, 0));
    let (r, wire) = send(&[(0, 1, 1024), (0, 2, 2000), (0, 1, 1024)], &[&line[..], b"!", &noise(2000), &line[..], b"!"].concat(), 1 << 20, true, false);
    assert!(r.iter().all(|x| x.0));
    let got = whole(&wire, true, false);
    assert_eq!(got[0], Ev::Msg(1, twice[..1024].to_vec()));
    assert_eq!(got[1], Ev::Msg(2, noise(2000)));
    assert_eq!(got[2], Ev::Msg(1, twice[..1024].to_vec()));
}

fn close() {
    let data = *b"\x03\xe8byex\x03\xe9";
    // the Close is the last frame: data, a Pong and another Close are refused after it
    let (r, wire) = send(&[(0, 8, 5), (0, 1, 1), (0, 10, 0), (0, 8, 0)], &data, 100, false, false);
    assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), [true, false, false, false]);
    assert_eq!(wire, *b"\x88\x05\x03\xe8bye");
    assert_eq!(send(&[(0, 8, 0)], &data, 100, false, false), (vec![(true, 2)], vec![0x88, 0]));
    // a Close over the cap is refused and does not close the queue
    let (r, wire) = send(&[(0, 8, 5), (0, 2, 1), (0, 8, 0)], b"\x03\xe8byez", 5, false, false);
    assert_eq!(r, [(false, 0), (true, 3), (true, 5)]);
    assert_eq!(wire, [0x82, 1, b'z', 0x88, 0]);
    // a full queue takes neither a Ping nor a Pong
    let (r, _) = send(&[(0, 2, 8), (0, 9, 0), (0, 10, 0)], &[0; 8], 10, false, false);
    assert_eq!(r, [(true, 10), (false, 10), (false, 10)]);
    // never compressed
    let (_, wire) = send(&[(0, 8, 125)], &[&[3u8, 0xe8][..], &[b'a'; 123]].concat(), 1000, true, false);
    assert_eq!((wire[0], wire[1], wire.len()), (0x88, 125, 127));
}

// Bytes that do not compress.
fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x2545f4914f6cdd1du64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

fn policy() {
    let never = 1i64 << 62;
    // preview tunnel: pause above 2 MiB, resume below 512 KiB
    let p = |q: i64, n: i64| sol::policy(q, n, (2 << 20) + 1, 512 << 10, never, never, never);
    assert_eq!(p(0, 2 << 20), 4);
    assert_eq!(p(0, (2 << 20) + 1), 6);
    assert_eq!(p(2 << 20, 0), 0);
    assert_eq!(p((512 << 10) - 1, 0), 4);
    assert_eq!(p(512 << 10, 0), 0);
    // terminal: disconnect above 8 MiB
    let t = |q: i64, n: i64| sol::policy(q, n, never, 0, never, never, 8 << 20);
    assert_eq!((t(8 << 20, 0), t(8 << 20, 1)), (0, 3));
    // screen: drop when more than 1 MiB waits
    let s = |q: i64, n: i64| sol::policy(q, n, never, 0, (1 << 20) + 1, 2 << 20, never);
    assert_eq!((s(1 << 20, 1), s((1 << 20) + 1, 1), s(0, (2 << 20) + 1), s(0, 2 << 20)), (0, 1, 1, 0));
}

const KEY_B64: &str = "dGhlIHNhbXBsZSBub25jZQ==";

fn request(line: &str, headers: &[(&str, &str)]) -> Vec<u8> {
    let mut r = format!("{line}\r\n");
    for (n, v) in headers {
        r += &format!("{n}: {v}\r\n");
    }
    (r + "\r\n").into_bytes()
}

fn upgrade() {
    let good = [("Host", "server.example.com"), ("Upgrade", "websocket"), ("Connection", "keep-alive, Upgrade"),
                ("Sec-WebSocket-Key", KEY_B64), ("Sec-WebSocket-Version", "13"),
                ("Sec-WebSocket-Protocol", "chat, superchat")];
    let ask = |m: &[u8]| sol::handshake(m, true, b"chat", "superchat").to_vec();
    let m = request("GET /chat HTTP/1.1", &good);
    let r = ask(&m);
    assert_eq!((r[0], r[1] as usize, r[2], r[8]), (101, m.len(), 0, 1));
    assert_eq!(&m[r[6] as usize..r[7] as usize], b"chat");
    let response: Vec<u8> = r[10..].iter().map(|&x| x as u8).collect();
    assert_eq!(
        String::from_utf8(response).unwrap(),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\nSec-WebSocket-Protocol: chat\r\n\r\n"
    );
    assert_eq!(sol::handshake(&m, true, b"", "chat ").to_vec()[8], 0);
    // a protocol that is not a token writes nothing
    assert_eq!(sol::handshake(&m, true, b"a\r\nX: y", "chat").to_vec().len(), 9);
    for n in 0..m.len() {
        assert_eq!(ask(&m[..n]), [0], "prefix {n}");
    }
    let with = |skip: &str, add: &[(&'static str, &'static str)]| {
        let mut h: Vec<(&str, &str)> = good.iter().filter(|(n, _)| *n != skip).copied().collect();
        h.extend_from_slice(add);
        ask(&request("GET /chat HTTP/1.1", &h))[0]
    };
    assert_eq!(with("", &[]), 101);
    for name in ["Host", "Upgrade", "Connection", "Sec-WebSocket-Key"] {
        assert_eq!(with(name, &[]), 400, "{name}");
    }
    assert_eq!(with("Sec-WebSocket-Version", &[]), 426);
    assert_eq!(with("Sec-WebSocket-Version", &[("Sec-WebSocket-Version", "8")]), 426);
    assert_eq!(with("Upgrade", &[("Upgrade", "h2c")]), 400);
    assert_eq!(with("Connection", &[("Connection", "close")]), 400);
    for key in ["", "abc", "dGhlIHNhbXBsZSBub25jZQ=", "dGhlIHNhbXBsZSBub25jZQ!=", "dGhlIHNhbXBsZSBub25j*Q=="] {
        assert_eq!(with("Sec-WebSocket-Key", &[("Sec-WebSocket-Key", key)]), 400, "{key}");
    }
    assert_eq!(with("", &[("Content-Length", "1")]), 400);
    assert_eq!(with("", &[("Transfer-Encoding", "chunked")]), 400);
    assert_eq!(ask(&request("POST /chat HTTP/1.1", &good))[0], 405);
    assert_eq!(ask(&request("GET /chat HTTP/1.0", &good))[0], 400);
    // the extension, spread over two fields
    let mut h = good.to_vec();
    h.push(("Sec-WebSocket-Extensions", "x-webkit-deflate-frame"));
    h.push(("Sec-WebSocket-Extensions", "permessage-deflate; client_max_window_bits"));
    let r = ask(&request("GET /chat HTTP/1.1", &h));
    assert_eq!(&r[2..6], [1, 0, 0, 0]);
    let response: Vec<u8> = r[10..].iter().map(|&x| x as u8).collect();
    assert!(String::from_utf8(response).unwrap().contains("\r\nSec-WebSocket-Extensions: permessage-deflate\r\n"));
    assert_eq!(&sol::handshake(&request("GET /chat HTTP/1.1", &h), false, b"", "x").to_vec()[2..6], [0, 0, 0, 0]);
    // a key or a version given twice
    assert_eq!(with("", &[("Sec-WebSocket-Key", KEY_B64)]), 400);
    assert_eq!(with("", &[("Sec-WebSocket-Version", "13")]), 426);
    // empty items before the first protocol, in one field and across two
    for protocols in [&[", , chat"][..], &["", ",", "chat"][..]] {
        let mut h: Vec<(&str, &str)> = good.iter().filter(|(n, _)| *n != "Sec-WebSocket-Protocol").copied().collect();
        h.extend(protocols.iter().map(|&v| ("Sec-WebSocket-Protocol", v)));
        let m = request("GET /chat HTTP/1.1", &h);
        let r = ask(&m);
        assert_eq!(&m[r[6] as usize..r[7] as usize], b"chat", "{protocols:?}");
    }
}

// RFC 7692, 7
fn offers() {
    let o = |v: &str| sol::offer(v.as_bytes(), true).to_vec();
    assert_eq!(o("permessage-deflate"), [1, 0, 0, 0]);
    assert_eq!(o("permessage-deflate; client_max_window_bits"), [1, 0, 0, 0]);
    assert_eq!(o("Permessage-Deflate ; client_max_window_bits=10"), [1, 0, 0, 0]);
    assert_eq!(o("permessage-deflate; server_max_window_bits=10"), [0, 0, 0, 0]);
    assert_eq!(o("permessage-deflate; server_max_window_bits=15"), [1, 0, 0, 1]);
    assert_eq!(o("permessage-deflate; server_max_window_bits=\"15\""), [1, 0, 0, 1]);
    assert_eq!(o("permessage-deflate; server_no_context_takeover; client_no_context_takeover"), [1, 1, 1, 0]);
    assert_eq!(
        o("permessage-deflate; client_max_window_bits; server_max_window_bits=10, permessage-deflate; client_max_window_bits"),
        [1, 0, 0, 0]
    );
    for bad in [
        "", "deflate-frame", "permessage-deflate; unknown", "permessage-deflate; server_max_window_bits",
        "permessage-deflate; client_max_window_bits=16", "permessage-deflate; client_max_window_bits=7",
        "permessage-deflate; server_no_context_takeover=1", "permessage-deflate;",
        "permessage-deflate; client_no_context_takeover; client_no_context_takeover",
    ] {
        assert_eq!(o(bad), [0, 0, 0, 0], "{bad}");
    }
    assert_eq!(sol::offer(b"permessage-deflate", false).to_vec(), [0, 0, 0, 0]);
    // a comma or a semicolon inside a quoted string separates nothing
    assert_eq!(o(r#"x; p="a, permessage-deflate""#), [0, 0, 0, 0]);
    assert_eq!(o(r#"x; p="a\"b, permessage-deflate""#), [0, 0, 0, 0]);
    assert_eq!(o(r#"x; p="a\"b, c", permessage-deflate"#), [1, 0, 0, 0]);
    assert_eq!(o(r#"permessage-deflate; p="a;b,c", permessage-deflate"#), [1, 0, 0, 0]);
}

fn main() {
    rfc6455();
    rfc7692();
    malformed();
    writer();
    bomb();
    queue();
    close();
    policy();
    upgrade();
    offers();
    println!("ws ok");
}
