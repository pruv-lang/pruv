// Differential test of pkgs/http1 against httparse on generated and mutated heads and chunked bodies.
// Pruv is stricter, so the rules are one-sided: what Pruv accepts httparse accepts with the same parts, and a
// head Pruv refuses that httparse accepts must break one of the listed strict rules.
#![allow(dead_code, unused_imports)]
mod sol;

const HEAD: i64 = 16384;
const FIELDS: i64 = 32;
const BODY: i64 = 1 << 20;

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
    fn pick<'a>(&mut self, xs: &'a [&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

const NOISE: &[u8] = b" \t\r\n:;,/.-_=\"\\aZ09\0\x01\x7f\x80\xff";

fn mutate(rng: &mut Rng, m: &mut Vec<u8>) {
    for _ in 0..rng.below(3) {
        if m.is_empty() {
            break;
        }
        let at = rng.below(m.len());
        let byte = NOISE[rng.below(NOISE.len())];
        match rng.below(4) {
            0 => m[at] = byte,
            1 => m.insert(at, byte),
            2 => {
                m.remove(at);
            }
            _ => m.truncate(at),
        }
    }
}

fn head(rng: &mut Rng, request: bool) -> Vec<u8> {
    let mut s = String::new();
    s.push_str(rng.pick(&["", "", "", "\r\n"]));
    if request {
        s.push_str(rng.pick(&["GET", "POST", "PUT", "DELETE", "M-SEARCH"]));
        s.push(' ');
        s.push_str(rng.pick(&["/", "/a/b?c=1&d=%20", "*", "http://h/x", "/~'!$()"]));
        s.push(' ');
        s.push_str(rng.pick(&["HTTP/1.1", "HTTP/1.1", "HTTP/1.0", "HTTP/2.0"]));
    } else {
        s.push_str(rng.pick(&["HTTP/1.1", "HTTP/1.1", "HTTP/1.0"]));
        s.push(' ');
        s.push_str(rng.pick(&["200", "206", "304", "101", "404", "500"]));
        s.push_str(rng.pick(&[" OK", " Partial Content", " ", ""]));
    }
    s.push_str("\r\n");
    for _ in 0..rng.below(6) {
        s.push_str(rng.pick(&["Host", "Content-Length", "Transfer-Encoding", "Connection", "X-a.b_c", "Accept"]));
        s.push_str(rng.pick(&[": ", ":", ":\t ", ": "]));
        s.push_str(rng.pick(&["a", "5", "0", "chunked", "close", "keep-alive", "text/plain; q=1", "", "v  w", "\u{e9}"]));
        s.push_str(rng.pick(&["\r\n", "\r\n", " \r\n"]));
    }
    s.push_str("\r\n");
    s.push_str(rng.pick(&["", "body", "GET /next HTTP/1.1\r\n\r\n"]));
    let mut m = s.into_bytes();
    mutate(rng, &mut m);
    m
}

fn bare_lf(m: &[u8]) -> bool {
    (0..m.len()).any(|i| m[i] == b'\n' && (i == 0 || m[i - 1] != b'\r'))
}

struct Theirs<'a> {
    used: usize,
    // method and target of a request; status code (as text) and reason of a response
    first: (Vec<u8>, &'a [u8]),
    minor: i64,
    headers: Vec<(&'a [u8], &'a [u8])>,
}

fn theirs(m: &[u8], request: bool) -> Result<Option<Theirs<'_>>, httparse::Error> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    // the slice of m that httparse returned, as a borrow of m rather than of the header array
    let back = |part: &[u8]| -> &[u8] {
        if part.is_empty() {
            return &[];
        }
        let at = part.as_ptr() as usize - m.as_ptr() as usize;
        &m[at..at + part.len()]
    };
    if request {
        let mut r = httparse::Request::new(&mut headers);
        let httparse::Status::Complete(used) = r.parse(m)? else {
            return Ok(None);
        };
        let spans = r.headers.iter().map(|h| (back(h.name.as_bytes()), back(h.value))).collect();
        let (method, path) = (back(r.method.unwrap().as_bytes()), back(r.path.unwrap().as_bytes()));
        Ok(Some(Theirs { used, first: (method.to_vec(), path), minor: r.version.unwrap().into(), headers: spans }))
    } else {
        let mut r = httparse::Response::new(&mut headers);
        let httparse::Status::Complete(used) = r.parse(m)? else {
            return Ok(None);
        };
        let code = r.code.unwrap().to_string().into_bytes();
        // httparse gives a fixed empty string for a reason with bytes outside ASCII
        let reason = r.reason.unwrap().as_bytes();
        let reason = if reason.is_empty() { &[][..] } else { back(reason) };
        let spans = r.headers.iter().map(|h| (back(h.name.as_bytes()), back(h.value))).collect();
        Ok(Some(Theirs { used, first: (code, reason), minor: r.version.unwrap().into(), headers: spans }))
    }
}

fn framing_field(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"content-length") || name.eq_ignore_ascii_case(b"transfer-encoding")
}

fn compare_head(m: &[u8], request: bool, tally: &mut [u64; 4]) {
    let ours = if request {
        sol::request(m, HEAD, FIELDS, BODY).to_vec()
    } else {
        sol::response(m, HEAD, FIELDS, BODY, false).to_vec()
    };
    let other = theirs(m, request);
    let shown = || String::from_utf8_lossy(m).into_owned();
    match ours[0] {
        0 => {
            assert!(!matches!(other, Ok(Some(_))), "we wait, httparse is complete: {:?}", shown());
            tally[0] += 1;
        }
        1 => {
            if let Ok(Some(t)) = other {
                // the strict rules: CRLF only, framing fields, a status of 100 or more, request-target bytes
                let strict = bare_lf(m)
                    || t.headers.iter().any(|h| framing_field(h.0))
                    || (!request && t.first.0.len() < 3)
                    || (request && t.first.1.iter().any(|&c| c >= 0x7f));
                assert!(strict, "refused {} but httparse accepts {:?}", ours[1], shown());
                tally[1] += 1;
            } else {
                tally[2] += 1;
            }
        }
        _ => {
            let t = match other {
                Ok(Some(t)) => t,
                Ok(None) => panic!("accepted, httparse waits: {:?}", shown()),
                Err(e) => panic!("accepted, httparse says {:?}: {:?}", e, shown()),
            };
            let span = |a: i64, b: i64| &m[a as usize..b as usize];
            assert_eq!(ours[1] as usize, t.used, "{:?}", shown());
            let fields_at = if request {
                assert_eq!((span(ours[2], ours[3]), span(ours[4], ours[5])), (&t.first.0[..], t.first.1), "{:?}", shown());
                assert_eq!(ours[6], t.minor, "{:?}", shown());
                10
            } else {
                assert_eq!(ours[2].to_string().as_bytes(), &t.first.0[..], "{:?}", shown());
                // httparse gives an empty reason for bytes outside ASCII
                if span(ours[3], ours[4]).is_ascii() {
                    assert_eq!(span(ours[3], ours[4]), t.first.1, "{:?}", shown());
                }
                assert_eq!(ours[5], t.minor, "{:?}", shown());
                9
            };
            let mine: Vec<(&[u8], &[u8])> = ours[fields_at..].chunks(4).map(|f| (span(f[0], f[1]), span(f[2], f[3]))).collect();
            assert_eq!(mine, t.headers, "{:?}", shown());
            tally[3] += 1;
        }
    }
}

// The reference chunked decoder: httparse reads each size line.
fn their_chunks(m: &[u8]) -> Option<(usize, Vec<u8>)> {
    let (mut at, mut data) = (0, Vec::new());
    loop {
        let Ok(httparse::Status::Complete((used, size))) = httparse::parse_chunk_size(&m[at..]) else {
            return None;
        };
        at += used;
        if size == 0 {
            loop {
                let end = m[at..].windows(2).position(|w| w == b"\r\n")?;
                at += end + 2;
                if end == 0 {
                    return Some((at, data));
                }
            }
        }
        let size = usize::try_from(size).ok()?;
        if size > m.len() - at || m.len() - at - size < 2 || &m[at + size..at + size + 2] != b"\r\n" {
            return None;
        }
        data.extend_from_slice(&m[at..at + size]);
        at += size + 2;
    }
}

fn chunked(rng: &mut Rng) -> Vec<u8> {
    let mut m = Vec::new();
    for _ in 0..rng.below(5) {
        let n = 1 + rng.below(40);
        let size = if rng.below(2) == 0 { format!("{:x}", n) } else { format!("{:X}", n) };
        m.extend_from_slice(size.as_bytes());
        m.extend_from_slice(rng.pick(&["", "", ";x=1", " ", ";a=\"b c\""]).as_bytes());
        m.extend_from_slice(b"\r\n");
        m.extend((0..n).map(|_| rng.next() as u8));
        m.extend_from_slice(b"\r\n");
    }
    m.extend_from_slice(rng.pick(&["0\r\n\r\n", "000\r\nX-T: 1\r\n\r\n"]).as_bytes());
    m.extend_from_slice(rng.pick(&["", "NEXT"]).as_bytes());
    mutate(rng, &mut m);
    m
}

fn main() {
    let mut rng = Rng(0x9e3779b97f4a7c15);
    let mut tally = [0u64; 4];
    for i in 0..400_000 {
        let request = i % 2 == 0;
        compare_head(&head(&mut rng, request), request, &mut tally);
    }
    let (mut same, mut stricter) = (0u64, 0u64);
    for _ in 0..200_000 {
        let m = chunked(&mut rng);
        let piece = 1 + rng.below(64) as i64;
        let ours = sol::body(&m, 2, 0, BODY, piece);
        match (ours[0], their_chunks(&m)) {
            (1, Some((used, data))) => {
                assert_eq!(ours[1] as usize, used, "{:?}", String::from_utf8_lossy(&m));
                assert!(ours[2..].iter().map(|&b| b as u8).eq(data.iter().copied()), "{:?}", String::from_utf8_lossy(&m));
                same += 1;
            }
            (1, None) => panic!("accepted a body the reference refuses: {:?}", String::from_utf8_lossy(&m)),
            _ => stricter += 1,
        }
    }
    println!("heads: more {} stricter {} both refuse {} same {}; chunked: same {} refused {}",
             tally[0], tally[1], tally[2], tally[3], same, stricter);
    assert!(tally[3] > 20_000 && same > 20_000, "the generator no longer reaches accepted input");
}
