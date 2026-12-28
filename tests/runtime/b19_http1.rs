// pkgs/http1: good and hostile heads and bodies, every byte split, smuggling cases, limits and writers.
const HEAD: i64 = 16384;
const FIELDS: i64 = 100;
const BODY: i64 = 8 << 20;

fn req(m: &[u8]) -> Vec<i64> {
    sol::request(m, HEAD, FIELDS, BODY).to_vec()
}
fn res(m: &[u8]) -> Vec<i64> {
    sol::response(m, HEAD, FIELDS, BODY, false).to_vec()
}
fn body(m: &[u8], framing: i64, length: i64, limit: i64, piece: i64) -> (i64, i64, Vec<u8>) {
    let r = sol::body(m, framing, length, limit, piece);
    (r[0], r[1], r[2..].iter().map(|&b| b as u8).collect())
}
fn text(m: &[u8], lo: i64, hi: i64) -> &str {
    std::str::from_utf8(&m[lo as usize..hi as usize]).unwrap()
}
fn fields_of<'a>(m: &'a [u8], r: &[i64], first: usize) -> Vec<(&'a str, &'a str)> {
    r[first..].chunks(4).map(|f| (text(m, f[0], f[1]), text(m, f[2], f[3]))).collect()
}

// A head arriving byte by byte: every shorter prefix asks for more, every longer one gives the same answer.
fn split_request(m: &[u8]) {
    let whole = req(m);
    assert_eq!(whole[0], 2, "{:?}", String::from_utf8_lossy(m));
    let used = whole[1] as usize;
    for n in 0..=m.len() {
        let part = req(&m[..n]);
        if n < used {
            assert_eq!(part, [0], "prefix {} of {:?}", n, String::from_utf8_lossy(m));
        } else {
            assert_eq!(part, whole, "prefix {}", n);
        }
    }
}
fn split_response(m: &[u8]) {
    let whole = res(m);
    assert_eq!(whole[0], 2, "{:?}", String::from_utf8_lossy(m));
    let used = whole[1] as usize;
    for n in 0..=m.len() {
        let part = res(&m[..n]);
        if n < used {
            assert_eq!(part, [0], "prefix {} of {:?}", n, String::from_utf8_lossy(m));
        } else {
            assert_eq!(part, whole, "prefix {}", n);
        }
    }
}
// A refused head: every prefix asks for more or already gives the same refusal.
fn refused(m: &[u8], status: i64, response: bool) {
    let f = if response { res } else { req };
    let shown = String::from_utf8_lossy(m).into_owned();
    assert_eq!(f(m), [1, status], "{:?}", shown);
    for n in 0..m.len() {
        let part = f(&m[..n]);
        assert!(part == [0] || part == [1, status], "prefix {} of {:?}: {:?}", n, shown, part);
    }
}

fn heads() {
    let m = b"POST /v1/x?q=1 HTTP/1.1\r\nHost: a.example\r\nContent-Length: 5\r\nX-Empty:\r\nX-Pad: \t v w \t \r\n\r\nhelloEXTRA";
    let r = req(m);
    assert_eq!(r[0], 2);
    assert_eq!(&m[r[1] as usize..], b"helloEXTRA");
    assert_eq!((text(m, r[2], r[3]), text(m, r[4], r[5])), ("POST", "/v1/x?q=1"));
    assert_eq!((r[6], r[7], r[8], r[9]), (1, 1, 1, 5));
    assert_eq!(fields_of(m, &r, 10), [("Host", "a.example"), ("Content-Length", "5"), ("X-Empty", ""), ("X-Pad", "v w")]);
    split_request(m);
    split_request(b"\r\n\r\nGET / HTTP/1.0\r\n\r\n");
    split_request(b"PUT /u HTTP/1.1\r\nTransfer-Encoding: CHUNKED\r\n\r\n0\r\n\r\n");
    assert_eq!(req(b"PUT /u HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\n")[8], 2);
    assert_eq!(req(b"GET / HTTP/1.1\r\n\r\n")[8], 0);
    // keep-alive
    assert_eq!(req(b"GET / HTTP/1.1\r\nConnection: close\r\n\r\n")[7], 0);
    assert_eq!(req(b"GET / HTTP/1.1\r\nconnection: Upgrade , CLOSE\r\n\r\n")[7], 0);
    assert_eq!(req(b"GET / HTTP/1.1\r\nConnection: closed\r\n\r\n")[7], 1);
    assert_eq!(req(b"GET / HTTP/1.0\r\n\r\n")[7], 0);
    assert_eq!(req(b"GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n")[7], 1);

    // smuggling: two lengths in any form
    for h in [
        "Content-Length: 5\r\nTransfer-Encoding: chunked",
        "Transfer-Encoding: chunked\r\nContent-Length: 5",
        "Content-Length: 5\r\ncontent-length: 5",
        "Content-Length: 5\r\nContent-Length: 6",
        "Content-Length: 5, 5",
        "Content-Length: +5",
        "Content-Length: -1",
        "Content-Length: 0x5",
        "Content-Length: 5 5",
        "Content-Length:",
        "Content-Length: 5\0",
        "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked",
        "Content-Length : 5",
        " Content-Length: 5",
        "Host: a\r\n Content-Length: 5",
        "Host: a\r\n\tfolded",
        "Content Length: 5",
        ": x",
        "NoColon",
        "A: b\rc",
        "A: b\nContent-Length: 5",
        "A: \x01",
        "A\0: b",
    ] {
        refused(format!("POST / HTTP/1.1\r\n{}\r\n\r\n", h).as_bytes(), 400, false);
    }
    for h in ["gzip", "gzip, chunked", "chunked, gzip", "xchunked", "chunked;q=1", ""] {
        refused(format!("POST / HTTP/1.1\r\nTransfer-Encoding: {}\r\n\r\n", h).as_bytes(), 501, false);
    }
    refused(b"POST / HTTP/1.0\r\nTransfer-Encoding: chunked\r\n\r\n", 400, false);
    for line in ["GET  / HTTP/1.1", "GET / HTTP/1.1 ", " GET / HTTP/1.1", "G(T / HTTP/1.1", "GET /a b HTTP/1.1",
                 "GET  HTTP/1.1", "/ HTTP/1.1", "GET / HTTP/1.1\n", "GET /\x7f HTTP/1.1", "GET /\u{e9} HTTP/1.1",
                 "GET / http/1.1", "GET / FTP/1.1"] {
        refused(format!("{}\r\n\r\n", line).as_bytes(), 400, false);
    }
    for v in ["HTTP/2.0", "HTTP/1.2", "HTTP/11"] {
        refused(format!("GET / {}\r\n\r\n", v).as_bytes(), 505, false);
    }
    // lengths against the body limit, including ones past i64
    for n in ["8388609", "9223372036854775808", "99999999999999999999999999"] {
        refused(format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", n).as_bytes(), 413, false);
    }
    assert_eq!(req(b"POST / HTTP/1.1\r\nContent-Length: 8388608\r\n\r\n")[9], 8388608);
    assert_eq!(req(b"POST / HTTP/1.1\r\nContent-Length: 000000000000000000000007\r\n\r\n")[9], 7);
    // head and field limits
    let line = b"GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\n\r\n";
    let n = line.len() as i64;
    assert_eq!(sol::request(line, n, 2, 0)[0], 2);
    assert_eq!(sol::request(line, n - 1, 2, 0).to_vec(), [1, 431]);
    assert_eq!(sol::request(line, n, 1, 0).to_vec(), [1, 431]);
    assert_eq!(sol::request(&line[..10], 10, 2, 0).to_vec(), [1, 431]);
    assert_eq!(sol::request(&line[..9], 10, 2, 0).to_vec(), [0]);
    assert_eq!(sol::request(b"", 0, 0, 0).to_vec(), [1, 431]);
    let mut long = b"GET / HTTP/1.1\r\nA: ".to_vec();
    long.resize(HEAD as usize + 10, b'x');
    assert_eq!(req(&long), [1, 431]);
    assert_eq!(req(&long[..HEAD as usize - 1]), [0]);
}

fn responses() {
    let m = b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 2-5/10\r\nContent-Length: 4\r\n\r\n2345";
    let r = res(m);
    assert_eq!((r[0], r[2], text(m, r[3], r[4]), r[7], r[8]), (2, 206, "Partial Content", 1, 4));
    assert_eq!(fields_of(m, &r, 9), [("Content-Range", "bytes 2-5/10"), ("Content-Length", "4")]);
    split_response(m);
    split_response(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n");
    split_response(b"HTTP/1.1 200 \r\n\r\nbytes until close");
    split_response(b"HTTP/1.0 404\r\n\r\n");
    let close = res(b"HTTP/1.1 200 OK\r\n\r\n");
    assert_eq!((close[6], close[7]), (0, 3));
    assert_eq!(res(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")[6..9], [1, 1, 0]);
    // no body whatever the fields say
    for code in [100, 101, 204, 304] {
        let m = format!("HTTP/1.1 {} X\r\nContent-Length: 7\r\n\r\n", code);
        assert_eq!(res(m.as_bytes())[7..9], [0, 0], "{}", code);
    }
    let head = sol::response(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n", HEAD, FIELDS, BODY, true);
    assert_eq!(head[7..9], [0, 0]);
    refused(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n", 413, true);
    for h in ["Content-Length: 1\r\nTransfer-Encoding: chunked", "Content-Length: 1\r\nContent-Length: 2",
              "Content-Length: a", "Transfer-Encoding: gzip"] {
        let status = if h.ends_with("gzip") { 501 } else { 400 };
        refused(format!("HTTP/1.1 200 OK\r\n{}\r\n\r\n", h).as_bytes(), status, true);
    }
    for line in ["HTTP/1.1 20 OK", "HTTP/1.1 2000 OK", "HTTP/1.1 099 OK", "HTTP/1.1  200 OK", "HTTP/1.1200 OK",
                 "HTTP/1.1 200 O\x01K"] {
        refused(format!("{}\r\n\r\n", line).as_bytes(), 400, true);
    }
    refused(b"HTTP/2 200 OK\r\n\r\n", 505, true);
    // connection reuse
    assert_eq!(res(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")[6], 0);
    assert_eq!(res(b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n")[6], 0);
    assert_eq!(res(b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n")[6], 1);
    assert_eq!(res(b"HTTP/1.1 200 OK\r\nConnection: keep-alive\r\n\r\n")[6], 0);
    // an interim response, then the final one from the bytes left over
    let two = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi";
    let first = res(two);
    let last = res(&two[first[1] as usize..]);
    assert_eq!((first[2], last[2], last[8]), (100, 200, 2));
    assert_eq!(&two[(first[1] + last[1]) as usize..], b"hi");
    // bodiless answers that announce chunked
    for code in [101, 204, 304] {
        let m = format!("HTTP/1.1 {} X\r\nTransfer-Encoding: chunked\r\n\r\n", code);
        assert_eq!(res(m.as_bytes())[7..9], [0, 0], "{}", code);
    }
    let head = sol::response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n", HEAD, FIELDS, BODY, true);
    assert_eq!(head[7..9], [0, 0]);
}

// The same result for every way the bytes can arrive.
fn every_piece(m: &[u8], framing: i64, length: i64, limit: i64, want: (i64, i64, &[u8])) {
    for piece in 1..=m.len().max(1) as i64 {
        let got = body(m, framing, length, limit, piece);
        assert_eq!((got.0, got.1), (want.0, want.1), "piece {} of {:?}", piece, String::from_utf8_lossy(m));
        if want.0 != 2 {
            assert_eq!(&got.2[..], want.2, "piece {} of {:?}", piece, String::from_utf8_lossy(m));
        }
    }
}

fn bodies() {
    every_piece(b"", 0, 0, 0, (1, 0, b""));
    every_piece(b"NEXT", 0, 0, 0, (1, 0, b""));
    every_piece(b"helloNEXT", 1, 5, 5, (1, 5, b"hello"));
    every_piece(b"hel", 1, 5, 5, (0, 0, b"hel"));
    every_piece(b"hello", 1, 5, 4, (2, 413, b""));
    every_piece(b"abc", 3, 0, 3, (0, 1, b"abc"));
    every_piece(b"abcd", 3, 0, 3, (2, 413, b""));

    // the whole declared length has arrived: the stream may end even before the Done step
    assert!(sol::whole_after_one_step(b"hello", 5));
    assert!(sol::whole_after_one_step(b"", 0));
    assert!(!sol::whole_after_one_step(b"hell", 5));

    let m = b"4;a=\"b\"\r\nWiki\r\n5 ;x\r\npedia\r\nE\r\n in\r\n\r\nchunks.\r\n000\r\nX-Sum: 1\r\n\r\nNEXT";
    let data = b"Wikipedia in\r\n\r\nchunks.";
    every_piece(m, 2, 0, BODY, (1, m.len() as i64 - 4, data));
    every_piece(m, 2, 0, data.len() as i64, (1, m.len() as i64 - 4, data));
    every_piece(m, 2, 0, data.len() as i64 - 1, (2, 413, b""));
    // cut anywhere: never complete
    for n in 0..m.len() - 4 {
        for piece in [1, 3, 100] {
            let got = body(&m[..n], 2, 0, BODY, piece);
            assert_eq!((got.0, got.1), (0, 0), "cut at {}", n);
            assert!(data.starts_with(&got.2));
        }
    }
    for bad in [
        &b"g\r\n"[..], b"0x5\r\nhello\r\n0\r\n\r\n", b"-1\r\n", b"+1\r\n", b" 1\r\na\r\n0\r\n\r\n", b"\r\n",
        b"1\na\r\n0\r\n\r\n", b"1\r\nab\r\n0\r\n\r\n", b"1\r\na\n0\r\n\r\n", b"1\r\na\r0\r\n\r\n", b"1 x\r\n",
        b"1 \r\na\r\n0\r\n\r\n", b"1;a\nb\r\na\r\n0\r\n\r\n",
        b"1;\x01\r\n", b"11111111111111111\r\n", b"00000000000000001\r\na\r\n", b"0\r\nbad trailer\r\n\r\n",
        b"0\r\n\rx",
    ] {
        every_piece(bad, 2, 0, BODY, (2, 400, b""));
    }
    for big in ["800001", "ffffffffffffffff", "100000000"] {
        every_piece(format!("{}\r\n", big).as_bytes(), 2, 0, BODY, (2, 413, b""));
    }
    let mut ext = b"1;".to_vec();
    ext.resize(4097, b'x');
    ext.extend_from_slice(b"\r\na\r\n0\r\n\r\n");
    for piece in [1, 4096, 100000] {
        assert_eq!(body(&ext, 2, 0, BODY, piece).1, 400);
    }
    let mut trailers = b"0\r\n".to_vec();
    for _ in 0..900 {
        trailers.extend_from_slice(b"T: 123456\r\n");
    }
    trailers.extend_from_slice(b"\r\n");
    let mut endless = b"0\r\nT: ".to_vec();
    endless.resize(20000, b'x');
    for piece in [1, 7, 100000] {
        assert_eq!(body(&trailers, 2, 0, BODY, piece).1, 431);
        assert_eq!(body(&endless, 2, 0, BODY, piece).1, 431);
    }
}

// Head framing drives the body reader, and what is left over is the next message.
fn pipelined() {
    let a = "POST /a HTTP/1.1\r\nContent-Length: 3\r\n\r\n";
    let b = "PUT /b HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: chunked\r\n\r\n";
    let c = "GET /c HTTP/1.1\r\n\r\n";
    let m = format!("{a}GET{b}2\r\nhi\r\n0\r\n\r\n{c}");
    let (a, b, c) = (a.len() as i64, b.len() as i64, c.len() as i64);
    let want = [a, 3, 1, b, 2, 2, c, 0, 0, m.len() as i64];
    assert_eq!(&sol::pipeline(m.as_bytes())[..], &want);
    let cut = &m.as_bytes()[..m.len() - 1];
    assert_eq!(&sol::pipeline(cut)[..], &[a, 3, 1, b, 2, 2, m.len() as i64 - c]);
}

// Trailers of exactly 8192 bytes are accepted however the closing blank line arrives.
fn trailer_limit() {
    let mut m = b"0\r\nT: ".to_vec();
    m.resize(m.len() + 8187, b'x');
    m.extend_from_slice(b"\r\n\r\n");
    for piece in [1, 7, m.len() as i64 - 1, 100000] {
        let got = body(&m, 2, 0, BODY, piece);
        assert_eq!((got.0, got.1), (1, m.len() as i64), "piece {}", piece);
    }
}

fn writers() {
    let data = b"some body bytes \r\n\0 and more, longer than sixteen";
    let w = sol::write_request("PUT", "/a?b=1", "x-id", "7 \u{e9}", data);
    let r = req(&w);
    assert_eq!(r[0], 2);
    assert_eq!((text(&w, r[2], r[3]), text(&w, r[4], r[5]), r[8]), ("PUT", "/a?b=1", 2));
    let used = r[1] as usize;
    every_piece(&w[used..], 2, 0, BODY, (1, (w.len() - used) as i64, data));
    for (m, t, n, v) in [
        ("GE T", "/", "a", "b"), ("", "/", "a", "b"), ("GET", "", "a", "b"), ("GET", "/ x", "a", "b"),
        ("GET", "/\r\nX: y", "a", "b"), ("GET", "/", "a:", "b"), ("GET", "/", "", "b"), ("GET", "/", "a b", "b"),
        ("GET", "/", "a", "b\r\nc"), ("GET", "/", "a", "b\n"), ("GET", "/", "a", "\r"), ("GET", "/", "a", "\0"),
        ("GET", "/", "a\r\n", "b"),
    ] {
        assert_eq!(sol::write_request(m, t, n, v, data).len(), 0, "{:?}", (m, t, n, v));
    }
    let w = sol::write_response(206, "Partial Content", 1234567890123, 42);
    assert_eq!(&w[..], b"HTTP/1.1 206 Partial Content\r\ncontent-length: 1234567890123\r\nrange: bytes=42-\r\n\r\n");
    assert_eq!(&sol::write_response(100, "", 0, 9)[..], b"HTTP/1.1 100 \r\ncontent-length: 0\r\nrange: bytes=9-\r\n\r\n");
    for (s, reason, n, o) in [(99, "x", 0, 0), (1000, "x", 0, 0), (200, "a\r\nb", 0, 0), (200, "x", -1, 0), (200, "x", 0, -1)] {
        assert_eq!(sol::write_response(s, reason, n, o).len(), 0);
    }
}

fn ranges() {
    for (v, size, want) in [
        ("bytes=0-", 10, &[1, 0, 10][..]), ("bytes=2-5", 10, &[1, 2, 6]), ("bytes=2-500", 10, &[1, 2, 10]),
        ("bytes=-3", 10, &[1, 7, 10]), ("bytes=-30", 10, &[1, 0, 10]), ("bytes=9-", 10, &[1, 9, 10]),
        ("bytes=10-", 10, &[2]), ("bytes=-0", 10, &[2]), ("bytes=0-", 0, &[2]), ("bytes=-1", 0, &[2]),
        ("bytes=5-4", 10, &[0]), ("bytes=0-1,3-4", 10, &[0]), ("bytes=a-", 10, &[0]), ("bytes=-", 10, &[0]),
        ("items=0-1", 10, &[0]), ("Bytes=0-", 10, &[1, 0, 10]), ("bytes=1", 10, &[0]), ("", 10, &[0]), ("bytes=99999999999999999999-", 10, &[2]),
    ] {
        assert_eq!(&sol::range(v.as_bytes(), size)[..], want, "{:?}", v);
    }
    for (v, want) in [
        ("bytes 2-5/10", &[1, 2, 6, 10][..]), ("bytes 0-0/1", &[1, 0, 1, 1]), ("bytes 2-5/*", &[1, 2, 6, -1]),
        ("bytes */10", &[2, 10]), ("Bytes 2-5/10", &[1, 2, 6, 10]), ("bytes */*", &[0]), ("bytes 5-2/10", &[0]), ("bytes 2-10/10", &[0]),
        ("bytes 2-5", &[0]), ("bytes 2/10", &[0]), ("bytes -5/10", &[0]), ("bytes 2-/10", &[0]), ("2-5/10", &[0]),
        ("bytes 2-5/", &[0]), ("bytes 2-99999999999999999999/*", &[0]), ("", &[0]),
    ] {
        assert_eq!(&sol::content_range(v.as_bytes())[..], want, "{:?}", v);
    }
}

fn main() {
    heads();
    responses();
    bodies();
    writers();
    ranges();
    pipelined();
    trailer_limit();
    println!("http1 ok");
}
