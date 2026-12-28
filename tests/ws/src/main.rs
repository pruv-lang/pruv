// pkgs/ws against tungstenite (framing, close, UTF-8), flate2 (permessage-deflate) and Node's WebSocket client.
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress};
use std::io::{Cursor, Read, Write};
use tungstenite::protocol::{Role, WebSocket, WebSocketConfig};
use tungstenite::{Error, Message};

mod sol;

const MAX: i64 = 1 << 20;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

#[derive(Debug, PartialEq, Clone)]
enum Ev {
    Msg(i64, Vec<u8>),
    Ctl(i64, Vec<u8>),
}

#[derive(Debug, PartialEq)]
enum End {
    Open,           // waiting for more bytes
    OpenText,       // the same with a text message unfinished
    Closed,         // a Close frame was delivered
    Bad(i64),
}

fn ours(stream: &[u8], deflate: bool, masked: bool) -> (Vec<Ev>, End) {
    let r = sol::receive(stream, MAX, deflate, masked, stream.len().max(1) as i64, 1).to_vec();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let (kind, a, b) = (r[i], r[i + 1], r[i + 2]);
        i += 3;
        match kind {
            1 | 2 => {
                let data: Vec<u8> = r[i..i + b as usize].iter().map(|&x| x as u8).collect();
                i += b as usize;
                if kind == 1 {
                    out.push(Ev::Msg(a, data));
                } else {
                    out.push(Ev::Ctl(a, data));
                    if a == 8 {
                        return (out, End::Closed);
                    }
                }
            }
            3 => return (out, End::Bad(a)),
            _ => return (out, if b == 1 { End::OpenText } else { End::Open }),
        }
    }
}

struct Pipe {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}
impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buf)
    }
}
impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn tung(input: &[u8], role: Role) -> WebSocket<Pipe> {
    let config = WebSocketConfig::default().max_message_size(Some(MAX as usize)).max_frame_size(Some(MAX as usize));
    let pipe = Pipe { input: Cursor::new(input.to_vec()), output: Vec::new() };
    WebSocket::from_raw_socket(pipe, role, Some(config))
}

fn theirs(stream: &[u8], role: Role) -> (Vec<Ev>, End) {
    let mut ws = tung(stream, role);
    let mut out = Vec::new();
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => out.push(Ev::Msg(1, t.as_bytes().to_vec())),
            Ok(Message::Binary(b)) => out.push(Ev::Msg(2, b.to_vec())),
            Ok(Message::Ping(b)) => out.push(Ev::Ctl(9, b.to_vec())),
            Ok(Message::Pong(b)) => out.push(Ev::Ctl(10, b.to_vec())),
            Ok(Message::Close(f)) => {
                let mut p = Vec::new();
                if let Some(f) = f {
                    p.extend(u16::from(f.code).to_be_bytes());
                    p.extend(f.reason.as_bytes());
                }
                out.push(Ev::Ctl(8, p));
                return (out, End::Closed);
            }
            Ok(Message::Frame(_)) => unreachable!(),
            Err(Error::Protocol(tungstenite::error::ProtocolError::ResetWithoutClosingHandshake))
            | Err(Error::ConnectionClosed)
            | Err(Error::Io(_)) => return (out, End::Open),
            Err(Error::Utf8(_)) => return (out, End::Bad(1007)),
            Err(Error::Capacity(_)) => return (out, End::Bad(1009)),
            Err(Error::Protocol(_)) => return (out, End::Bad(1002)),
            Err(e) => panic!("{e:?} on {stream:02x?}"),
        }
    }
}

fn frame(r: &mut Rng, b0: u8, payload: &[u8], masked: bool) -> Vec<u8> {
    let n = payload.len();
    let m = if masked { 0x80 } else { 0 };
    let mut f = vec![b0];
    // now and then a longer length form than needed, which peers accept
    let form = if n > 65535 { 2 } else if n > 125 { 1 + usize::from(r.one_in(50)) } else if r.one_in(50) && b0 & 8 == 0 { 1 } else { 0 };
    match form {
        0 => f.push(m | n as u8),
        1 => {
            f.push(m | 126);
            f.extend((n as u16).to_be_bytes());
        }
        _ => {
            f.push(m | 127);
            f.extend((n as u64).to_be_bytes());
        }
    }
    if masked {
        let key = (r.next() as u32).to_be_bytes();
        f.extend(key);
        f.extend(payload.iter().enumerate().map(|(i, b)| b ^ key[i % 4]));
    } else {
        f.extend_from_slice(payload);
    }
    f
}

fn body(r: &mut Rng, text: bool) -> Vec<u8> {
    let n = match r.below(8) {
        0 => 0,
        1..=4 => r.below(40),
        5 => 124 + r.below(4),
        6 => r.below(3000),
        _ => {
            if r.one_in(10) {
                65534 + r.below(4)
            } else {
                r.below(9000)
            }
        }
    };
    if !text {
        return (0..n).map(|_| r.next() as u8).collect();
    }
    let chars = ['a', ' ', '\n', 'é', '€', '한', '😀', '\u{fffd}', 'z', '"'];
    let mut s = String::new();
    while s.len() < n {
        s.push(chars[r.below(chars.len())]);
    }
    s.into_bytes()
}

// Cuts a payload into up to four pieces.
fn pieces<'a>(r: &mut Rng, p: &'a [u8]) -> Vec<&'a [u8]> {
    let mut cuts = vec![0, p.len()];
    for _ in 0..r.below(4) {
        cuts.push(r.below(p.len() + 1));
    }
    cuts.sort_unstable();
    cuts.windows(2).map(|w| &p[w[0]..w[1]]).collect()
}

fn control(r: &mut Rng) -> (u8, Vec<u8>) {
    let op = if r.one_in(6) { 8 } else { 9 + r.below(2) as u8 };
    let mut p: Vec<u8> = (0..r.below(126)).map(|_| b'r').collect();
    if op == 8 {
        if p.len() > 120 {
            p.truncate(120);
        }
        let code: u16 = [1000, 1001, 1008, 1011, 3000, 4999][r.below(6)];
        if r.one_in(3) {
            p.clear();
        } else {
            let mut q = code.to_be_bytes().to_vec();
            q.extend(p);
            p = q;
        }
    }
    (op, p)
}

fn random_stream(r: &mut Rng, masked: bool) -> Vec<u8> {
    let mut s = Vec::new();
    for _ in 0..1 + r.below(6) {
        if r.one_in(4) {
            let (op, p) = control(r);
            s.extend(frame(r, 0x80 | op, &p, masked));
            continue;
        }
        let text = r.one_in(2);
        let mut payload = body(r, text);
        if text && !payload.is_empty() && r.one_in(8) {
            let at = r.below(payload.len());
            payload[at] = [0x80, 0xc0, 0xf8, 0xff, 0xed][r.below(5)];
        }
        let parts = pieces(r, &payload);
        for (i, part) in parts.iter().enumerate() {
            let op = if i > 0 { 0 } else if text { 1 } else { 2 };
            let fin = if i + 1 == parts.len() { 0x80 } else { 0 };
            s.extend(frame(r, fin | op, part, masked));
            if fin == 0 && r.one_in(4) {
                let (op, p) = control(r);
                s.extend(frame(r, 0x80 | op, &p, masked));
            }
        }
    }
    s
}

// Valid streams and damaged ones: the same messages, and both refuse or neither does.
fn framing() {
    let mut r = Rng(0x9e3779b97f4a7c15);
    let mut kinds = [0usize; 4];
    for case in 0..30_000 {
        let masked = !r.one_in(4);
        let mut s = random_stream(&mut r, masked);
        let mut cut = false;
        match r.below(6) {
            0 => {
                // damage a few bytes, mostly near a header
                for _ in 0..1 + r.below(3) {
                    let at = if r.one_in(2) { r.below(s.len().min(16)) } else { r.below(s.len()) };
                    s[at] ^= 1 << r.below(8);
                }
                cut = true;
            }
            1 => {
                s.truncate(r.below(s.len()) + 1);
                cut = true;
            }
            2 => {
                let at = r.below(s.len());
                let junk: Vec<u8> = (0..1 + r.below(8)).map(|_| r.next() as u8).collect();
                s.splice(at..at, junk);
                cut = true;
            }
            _ => {}
        }
        let (a, ea) = ours(&s, false, masked);
        let (b, eb) = theirs(&s, if masked { Role::Server } else { Role::Client });
        let shown = || format!("case {case} masked {masked} {:02x?}\nours {a:?} {ea:?}\ntung {b:?} {eb:?}", &s[..s.len().min(96)]);
        // tungstenite delivers a Close with a bad code as a close; here it is refused.
        let bad_close = matches!(ea, End::Bad(1002) | End::Bad(1007)) && eb == End::Closed && a[..] == b[..b.len() - 1];
        if bad_close {
            continue;
        }
        // tungstenite checks text as fragments arrive and here the whole message is checked, so control frames
        // between the fragments of a bad text message are still delivered here.
        let early = eb == End::Bad(1007) && matches!(ea, End::Bad(_) | End::OpenText | End::Closed)
            && a.starts_with(&b) && a[b.len()..].iter().all(|e| matches!(e, Ev::Ctl(..)));
        if !early {
            assert_eq!(a, b, "{}", shown());
        }
        let same = early || match (&ea, &eb) {
            (End::Bad(_), End::Bad(_)) | (End::Closed, End::Closed) => true,
            (End::Open | End::OpenText, End::Open) => true,
            // a header refused here before the payload it announces has arrived
            (End::Bad(_), End::Open) => cut,
            _ => false,
        };
        assert!(same, "{}", shown());
        kinds[match ea {
            End::Open | End::OpenText => 0,
            End::Closed => 1,
            End::Bad(1002) => 2,
            End::Bad(_) => 3,
        }] += 1;
    }
    println!("framing: {} cases (open, closed, protocol, utf8/size = {kinds:?})", kinds.iter().sum::<usize>());
}

fn deflate_with(c: &mut Compress, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 4 + 64);
    let before = c.total_in();
    c.compress_vec(data, &mut out, FlushCompress::Sync).unwrap();
    assert_eq!((c.total_in() - before) as usize, data.len());
    assert!(out.ends_with(&[0, 0, 0xff, 0xff]), "{}", data.len());
    out.truncate(out.len() - 4);
    out
}

// Text with repeats near and far, so that matches reach back into earlier messages.
fn prose(r: &mut Rng, n: usize) -> Vec<u8> {
    let words = ["event ", "session ", "\"id\":", "{", "}", "true,", "chunk ", "한글 ", "12345 ", "\n"];
    let mut s = String::new();
    while s.len() < n {
        s.push_str(words[r.below(words.len())]);
        if r.one_in(20) {
            s.push_str(&format!("{:x}", r.next()));
        }
    }
    s.into_bytes()
}

// A message that ends its stream (RFC 7692, 7.2.3.4), from a compressor that remembers nothing.
fn deflate_final(level: u32, data: &[u8]) -> Vec<u8> {
    let mut c = Compress::new(Compression::new(level), false);
    let mut out = Vec::with_capacity(data.len() + data.len() / 4 + 64);
    let status = c.compress_vec(data, &mut out, FlushCompress::Finish).unwrap();
    assert_eq!(status, flate2::Status::StreamEnd);
    out.push(0);
    out
}

// flate2 compresses, we inflate: every level, context kept or not, streams ended in the middle, fragmented.
fn inflating() {
    let mut r = Rng(7);
    let mut total = 0;
    for case in 0..1500 {
        let level = r.below(10) as u32;
        let takeover = !r.one_in(4);
        let mut c = Compress::new(Compression::new(level), false);
        let mut s = Vec::new();
        let mut want = Vec::new();
        for _ in 0..1 + r.below(5) {
            let n = if r.one_in(20) { 40_000 + r.below(100_000) } else { r.below(3000) };
            let text = r.one_in(2);
            let data = if text { prose(&mut r, n) } else if r.one_in(3) { body(&mut r, false) } else { prose(&mut r, n) };
            if !takeover {
                c.reset();
            }
            let packed = if r.one_in(6) {
                // what follows may not refer back past this message
                c.reset();
                deflate_final(level, &data)
            } else {
                deflate_with(&mut c, &data)
            };
            let parts = pieces(&mut r, &packed);
            for (i, part) in parts.iter().enumerate() {
                let op = if i > 0 { 0 } else if text { 0x41 } else { 0x42 };
                let fin = if i + 1 == parts.len() { 0x80 } else { 0 };
                s.extend(frame(&mut r, fin | op, part, true));
            }
            total += data.len();
            want.push(Ev::Msg(if text { 1 } else { 2 }, data));
        }
        let (got, end) = ours(&s, true, true);
        assert_eq!(end, End::Open, "case {case} level {level}");
        assert!(got == want, "case {case} level {level} takeover {takeover}");
    }
    println!("inflating: 1500 streams, {total} bytes");
}

// Damaged compressed messages: whatever is still accepted here, flate2 inflates to the same bytes.
fn damaged() {
    let mut r = Rng(23);
    let (mut accepted, mut refused) = (0, 0);
    for case in 0..20_000 {
        let mut c = Compress::new(Compression::new(r.below(10) as u32), false);
        let n = r.below(600);
        let data = prose(&mut r, n);
        let mut packed = deflate_with(&mut c, &data);
        for _ in 0..1 + r.below(3) {
            let at = r.below(packed.len());
            match r.below(3) {
                0 => packed[at] ^= 1 << r.below(8),
                1 => packed[at] = r.next() as u8,
                _ => packed.truncate(at.max(1)),
            }
        }
        let s = frame(&mut r, 0xc2, &packed, true);
        let (got, end) = ours(&s, true, true);
        if end != End::Open {
            assert!(got.is_empty() && matches!(end, End::Bad(1007) | End::Bad(1009)), "case {case}: {end:?}");
            refused += 1;
            continue;
        }
        let mut input = packed.clone();
        input.extend([0, 0, 0xff, 0xff]);
        let mut d = Decompress::new(false);
        let mut out = Vec::with_capacity(MAX as usize + 1);
        let status = d.decompress_vec(&input, &mut out, FlushDecompress::Sync).unwrap_or_else(|e| {
            panic!("case {case}: accepted here, flate2 says {e}: {packed:02x?}")
        });
        // flate2 stops at the end of a stream; here the bytes after it continue the window
        if status == flate2::Status::StreamEnd && (d.total_in() as usize) < input.len() {
            continue;
        }
        assert!(got == [Ev::Msg(2, out)], "case {case}: {packed:02x?}");
        accepted += 1;
    }
    println!("damaged: {accepted} accepted alike, {refused} refused");
}

// We queue, flate2 and tungstenite read.
fn sending() {
    let mut r = Rng(11);
    let mut packed_frames = 0;
    for case in 0..600 {
        let deflate = !r.one_in(3);
        let reset = r.one_in(3);
        let mut script = Vec::new();
        let mut data = Vec::new();
        let mut want = Vec::new();
        for _ in 0..1 + r.below(12) {
            if r.one_in(4) {
                script.extend([1, r.below(5000) as i64, 0]);
                continue;
            }
            let op = [1i64, 2, 9][r.below(3)];
            let n = if op == 9 { r.below(126) } else if r.one_in(10) { 30_000 + r.below(80_000) } else { r.below(4000) };
            let p = if op == 2 && r.one_in(3) { (0..n).map(|_| r.next() as u8).collect() } else { prose(&mut r, n) };
            let p = if op == 9 { p[..n.min(p.len())].to_vec() } else { p };
            script.extend([0, op, p.len() as i64]);
            data.extend_from_slice(&p);
            want.push(if op == 9 { Ev::Ctl(op, p) } else { Ev::Msg(op, p) });
        }
        let res = sol::send(&script, &data, MAX * 16, deflate, reset).to_vec();
        let k = res[0] as usize;
        let wire: Vec<u8> = res[1 + 2 * k..].iter().map(|&x| x as u8).collect();
        if !deflate {
            let (got, end) = theirs(&wire, Role::Client);
            assert!(got == want && end == End::Open, "case {case}");
            continue;
        }
        let mut d = Decompress::new(false);
        let mut got = Vec::new();
        let mut at = 0;
        while at < wire.len() {
            let (b0, len) = (wire[at], wire[at + 1] as usize);
            let (n, p) = match len {
                126 => (u16::from_be_bytes([wire[at + 2], wire[at + 3]]) as usize, at + 4),
                127 => (u64::from_be_bytes(wire[at + 2..at + 10].try_into().unwrap()) as usize, at + 10),
                n => (n, at + 2),
            };
            at = p + n;
            let op = i64::from(b0 & 15);
            let mut payload = wire[p..p + n].to_vec();
            assert_eq!(b0 & 0xb0, 0x80, "case {case}");
            if b0 & 0x40 != 0 {
                packed_frames += 1;
                payload.extend([0, 0, 0xff, 0xff]);
                if reset {
                    d.reset(false);
                }
                let mut out = Vec::with_capacity(1 << 18);
                let before = d.total_in();
                d.decompress_vec(&payload, &mut out, FlushDecompress::Sync).unwrap();
                assert_eq!((d.total_in() - before) as usize, payload.len(), "case {case}");
                payload = out;
            } else if op != 9 && payload.len() >= 1024 {
                // sent plain because it did not compress: both ends start over
                d.reset(false);
            }
            got.push(if op >= 8 { Ev::Ctl(op, payload) } else { Ev::Msg(op, payload) });
        }
        assert!(got == want, "case {case} reset {reset}");
    }
    println!("sending: 600 queues, {packed_frames} compressed frames read by flate2");
}

// Frames written by each side are read by the other.
fn writing() {
    let mut r = Rng(13);
    for case in 0..2000 {
        let text = r.one_in(2);
        let p = body(&mut r, text);
        let op = if text { 1 } else { 2 };
        let want = vec![Ev::Msg(op, p.clone())];
        let client = sol::frame(op, true, false, &p, true, i64::from(r.next() as u32)).to_vec();
        assert!(theirs(&client, Role::Server) == (want.clone(), End::Open), "case {case}");
        let server = sol::frame(op, true, false, &p, false, 0).to_vec();
        assert!(theirs(&server, Role::Client) == (want.clone(), End::Open), "case {case}");
        for (role, masked) in [(Role::Client, true), (Role::Server, false)] {
            let mut ws = tung(&[], role);
            let m = if text { Message::text(String::from_utf8(p.clone()).unwrap()) } else { Message::binary(p.clone()) };
            ws.send(m).unwrap();
            let wire = std::mem::take(&mut ws.get_mut().output);
            assert!(ours(&wire, false, masked) == (want.clone(), End::Open), "case {case}");
        }
    }
    println!("writing: 2000 messages in both directions");
}

fn accept_keys() {
    let mut r = Rng(17);
    let chars = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for _ in 0..500 {
        let key: String = (0..22).map(|_| chars[r.below(64)] as char).collect::<String>() + "==";
        let req = format!(
            "GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: {key}\r\n\r\n"
        );
        let res = sol::handshake(req.as_bytes(), false, b"", "x").to_vec();
        let text: Vec<u8> = res[10..].iter().map(|&x| x as u8).collect();
        let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
        assert!(String::from_utf8(text).unwrap().contains(&format!("Sec-WebSocket-Accept: {accept}\r\n")));
    }
    println!("accept: 500 keys");
}

// A server over the harness entries for one connection. The receive and send states are rebuilt from the bytes
// each time, which gives the same output because both are deterministic.
fn serve(mut sock: std::net::TcpStream) {
    sock.set_read_timeout(Some(std::time::Duration::from_secs(30))).unwrap();
    let mut chunk = [0u8; 65536];
    let mut buf = Vec::new();
    let (used, deflate) = loop {
        let n = sock.read(&mut chunk).unwrap();
        assert!(n > 0);
        buf.extend_from_slice(&chunk[..n]);
        let res = sol::handshake(&buf, true, b"lair.web.v1", "lair.web.v1").to_vec();
        if res[0] == 0 {
            continue;
        }
        assert_eq!((res[0], res[8]), (101, 1));
        let response: Vec<u8> = res[10..].iter().map(|&x| x as u8).collect();
        sock.write_all(&response).unwrap();
        break (res[1] as usize, res[2] == 1);
    };
    assert!(deflate);
    buf.drain(..used);
    let (mut handled, mut written) = (0, 0);
    let (mut script, mut data) = (Vec::new(), Vec::new());
    loop {
        let (events, end) = if buf.is_empty() { (Vec::new(), End::Open) } else { ours(&buf, deflate, true) };
        for e in &events[handled..] {
            let (op, p) = match e {
                Ev::Msg(op, p) => (*op, p),
                Ev::Ctl(9, p) => (10, p),
                Ev::Ctl(8, p) => (8, p),
                Ev::Ctl(..) => continue,
            };
            script.extend([0, op, p.len() as i64]);
            data.extend_from_slice(p);
        }
        handled = events.len();
        if !script.is_empty() {
            let res = sol::send(&script, &data, 64 << 20, deflate, false).to_vec();
            let k = res[0] as usize;
            let wire: Vec<u8> = res[1 + 2 * k..].iter().map(|&x| x as u8).collect();
            sock.write_all(&wire[written..]).unwrap();
            written = wire.len();
        }
        match end {
            End::Closed => return,
            End::Bad(code) => panic!("the client was refused with {code}"),
            _ => {}
        }
        let n = sock.read(&mut chunk).unwrap();
        assert!(n > 0, "the client went away");
        buf.extend_from_slice(&chunk[..n]);
    }
}

fn loopback(client: &str) {
    if std::process::Command::new("node").arg("--version").output().is_err() {
        println!("loopback: skipped, no node");
        return;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut node = std::process::Command::new("node").arg(client).arg(port.to_string()).spawn().unwrap();
    listener.set_nonblocking(true).unwrap();
    let sock = loop {
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if let Some(status) = node.try_wait().unwrap() {
                    assert_eq!(status.code(), Some(77), "node ended before connecting");
                    println!("loopback: skipped, node has no WebSocket");
                    return;
                }
                std::thread::yield_now();
            }
            Err(e) => panic!("{e}"),
        }
    };
    sock.set_nonblocking(false).unwrap();
    serve(sock);
    assert!(node.wait().unwrap().success(), "the node client failed");
    println!("loopback: node client ok");
}

fn main() {
    framing();
    inflating();
    damaged();
    sending();
    writing();
    accept_keys();
    loopback(&std::env::args().nth(1).expect("path of client.js"));
    println!("ws diff ok");
}
