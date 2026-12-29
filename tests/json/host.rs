//! Runs pkgs/json through harness.pruv: fixed expectations, deep and large documents, and a case file that
//! compare.mjs checks against Node. Every case that fits the hand parser's limits is also compared with it
//! (bench/l3/json/hand/hand_json.rs: same tape, same error kind and position).
mod sol;
#[allow(dead_code)]
mod hand;

use std::io::Write;

const WIDTH: usize = 6;
const MIB: usize = 1024 * 1024;

fn is_wtf8(bytes: &[u8]) -> bool {
    // Well-formed WTF-8 is UTF-8 plus lone surrogates: a high one is never followed by a low one.
    let mut i = 0;
    let mut high = false;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if rest.len() >= 3 && rest[0] == 0xED && (0xA0..=0xBF).contains(&rest[1]) && rest[2] & 0xC0 == 0x80 {
            let low = rest[1] >= 0xB0;
            if high && low {
                return false;
            }
            high = !low;
            i += 3;
            continue;
        }
        high = false;
        let step = match std::str::from_utf8(&rest[..rest.len().min(4)]) {
            Ok(text) => text.chars().next().unwrap().len_utf8(),
            Err(error) if error.valid_up_to() > 0 => {
                std::str::from_utf8(&rest[..error.valid_up_to()]).unwrap().chars().next().unwrap().len_utf8()
            }
            Err(_) => return false,
        };
        i += step;
    }
    true
}

fn number_text(data: &[u8], record: &[i64]) -> Vec<u8> {
    let raw = std::str::from_utf8(&data[record[1] as usize..record[2] as usize]).unwrap();
    sol::number(raw.parse::<f64>().unwrap())
}

/// The document written again from its tape, without recursion, with strings through wtf8_append and
/// push_wtf8 and numbers through push_number. Duplicate members are all written, in input order.
fn rewrite(data: &[u8], tape: &[i64]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut open: Vec<(usize, u8)> = Vec::new();
    for (id, record) in tape.chunks_exact(WIDTH).enumerate() {
        if !matches!(out.last(), None | Some(b'[' | b'{' | b':')) {
            out.push(b',');
        }
        match record[0] {
            0 => out.extend_from_slice(b"null"),
            1 => out.extend_from_slice(b"false"),
            2 => out.extend_from_slice(b"true"),
            3 => out.extend_from_slice(&number_text(data, record)),
            4 | 7 => {
                let text = sol::text(data, record[1], record[2]);
                assert!(is_wtf8(&text), "not WTF-8: {text:?}");
                out.extend_from_slice(&sol::quote(&text));
                if record[0] == 7 {
                    out.push(b':');
                }
            }
            5 => {
                out.push(b'[');
                open.push((record[3] as usize, b']'));
            }
            6 => {
                out.push(b'{');
                open.push((record[3] as usize, b'}'));
            }
            other => panic!("record kind {other}"),
        }
        while open.last().is_some_and(|&(end, _)| end == id + 1) {
            out.push(open.pop().unwrap().1);
        }
    }
    assert!(open.is_empty());
    out
}

/// Ok(tape) or Err((kind, position)).
type Parsed = Result<Vec<i64>, (i64, i64)>;

fn unpack(mut out: Vec<i64>) -> Parsed {
    if out[0] == 0 {
        return Err((out[1], out[2]));
    }
    out.remove(0);
    Ok(out)
}

fn parse(data: &[u8]) -> Parsed {
    unpack(sol::parse_json(data))
}

/// parse and parse_object_line share parse_json's core: `parse` gives the same result, its object mode accepts an
/// object root only, and the line entry reports invalid UTF-8 without an offset.
fn compare_entries(data: &[u8], ours: &Parsed) {
    let start = data.iter().position(|byte| !b" \t\r\n".contains(byte));
    let valid = std::str::from_utf8(data).is_ok();
    let object = match start {
        Some(at) if valid && data[at] != b'{' => Err((6, at as i64)),
        _ => ours.clone(),
    };
    let line = if valid { object.clone() } else { Err((4, 0)) };
    let shown = || String::from_utf8_lossy(&data[..data.len().min(200)]).into_owned();
    assert!(unpack(sol::parse_mode(data, false)) == *ours, "parse differs on {:?}", shown());
    assert!(unpack(sol::parse_mode(data, true)) == object, "parse in object mode differs on {:?}", shown());
    assert!(unpack(sol::parse_object_line(data)) == line, "parse_object_line differs on {:?}", shown());
}

fn max_depth(tape: &[i64]) -> usize {
    let mut open: Vec<usize> = Vec::new();
    let mut deepest = 0;
    for (id, record) in tape.chunks_exact(WIDTH).enumerate() {
        while open.last().is_some_and(|&end| end <= id) {
            open.pop();
        }
        if matches!(record[0], 5 | 6) {
            open.push(record[3] as usize);
            deepest = deepest.max(open.len());
        }
    }
    deepest
}

fn compare_with_hand(data: &[u8], ours: &Result<Vec<i64>, (i64, i64)>) -> bool {
    let theirs = hand::parse_tape(data);
    if theirs[0] == -1 && theirs[2] == 3 {
        return false;
    }
    let theirs = if theirs[0] == -1 { Err((theirs[2], theirs[1])) } else { Ok(theirs) };
    assert!(*ours == theirs, "hand parser differs on {:?}", String::from_utf8_lossy(data));
    true
}

fn compare_with_counted(data: &[u8], ours: &Result<Vec<i64>, (i64, i64)>) {
    let mut counted = sol::parse_counted(data);
    match ours {
        Ok(tape) if max_depth(tape) <= 128 => {
            assert_eq!(counted.remove(0), 1);
            assert!(&counted == tape, "parse_counted differs on {:?}", String::from_utf8_lossy(data));
        }
        Ok(_) => assert_eq!(&counted[..2], &[0, 3], "parse_counted accepts more than 128 levels"),
        Err(_) => assert_eq!(counted[0], 0),
    }
}

fn read_cases(path: &str) -> Vec<Vec<u8>> {
    let bytes = std::fs::read(path).unwrap();
    let mut at = 0;
    let mut cases = Vec::new();
    while at < bytes.len() {
        let size = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        cases.push(bytes[at + 4..at + 4 + size].to_vec());
        at += 4 + size;
    }
    cases
}

fn write_case(out: &mut Vec<u8>, status: u8, payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32 + 1).to_le_bytes());
    out.push(status);
    out.extend_from_slice(payload);
}

/// Status 1 and the rewritten document, or status 0 and "kind position".
fn documents(cases: &str, results: &str) {
    let mut out = Vec::new();
    let mut hand_compared = 0;
    let cases = read_cases(cases);
    for data in &cases {
        let parsed = parse(data);
        hand_compared += compare_with_hand(data, &parsed) as usize;
        compare_with_counted(data, &parsed);
        compare_entries(data, &parsed);
        match parsed {
            Ok(tape) => write_case(&mut out, 1, &rewrite(data, &tape)),
            Err((kind, position)) => write_case(&mut out, 0, format!("{kind} {position}").as_bytes()),
        }
    }
    std::fs::File::create(results).unwrap().write_all(&out).unwrap();
    println!("{} documents ({hand_compared} also against the hand parser)", cases.len());
}

/// Each case is an f64 in eight little-endian bytes; the result is push_number's text.
fn numbers(cases: &str, results: &str) {
    let mut out = Vec::new();
    for data in read_cases(cases) {
        let x = f64::from_le_bytes(data.as_slice().try_into().unwrap());
        write_case(&mut out, 1, &sol::number(x));
    }
    std::fs::File::create(results).unwrap().write_all(&out).unwrap();
}

fn decoded(token: &[u8]) -> Vec<u8> {
    assert!(parse(token).is_ok(), "{:?}", String::from_utf8_lossy(token));
    sol::text(token, 0, token.len() as i64)
}

fn fixed_expectations() {
    let strings: &[(&str, &[u8])] = &[
        (r#""""#, b""),
        (r#""plain é 😀""#, "plain é 😀".as_bytes()),
        (r#""\"\\\/\b\f\n\r\t""#, b"\"\\/\x08\x0c\n\r\t"),
        (r#""\u0000\u007f\u0080""#, b"\x00\x7f\xc2\x80"),
        (r#""\ud83d\ude00""#, b"\xf0\x9f\x98\x80"),
        (r#""\uD800""#, b"\xed\xa0\x80"),
        (r#""\udfff""#, b"\xed\xbf\xbf"),
        (r#""\udc00\ud800""#, b"\xed\xb0\x80\xed\xa0\x80"),
        (r#""\ud800x""#, b"\xed\xa0\x80x"),
        (r#""\ud800\n""#, b"\xed\xa0\x80\n"),
        (r#""\ud800\ud83d\ude00""#, b"\xed\xa0\x80\xf0\x9f\x98\x80"),
        (r#""é\ud800é""#, b"\xc3\xa9\xed\xa0\x80\xc3\xa9"),
    ];
    for (token, expected) in strings {
        assert_eq!(decoded(token.as_bytes()), *expected, "{token}");
    }
    let keys = br#"{"k\u00e9":{},"\udc00":"v"}"#;
    assert_eq!(sol::record_text(keys, 1), b">k\xc3\xa9", "a key record");
    assert_eq!(sol::record_text(keys, 3), b">\xed\xb0\x80");
    assert_eq!(sol::record_text(keys, 4), b">v");
    assert_eq!(sol::record_text(keys, 2), [b'>', 2], "an object has no text");
    assert_eq!(sol::record_text(keys, -1), [b'>', 3]);
    assert_eq!(sol::record_text(keys, 5), [b'>', 3]);
    let document = br#"{"a":"first","b":2,"a":"\ud800","\u0063":"c","\ud800":"lone"}"#;
    assert_eq!(sol::field(document, "a"), b"\xed\xa0\x80", "the last duplicate wins");
    assert_eq!(sol::field(document, "c"), b"c");
    assert_eq!(sol::field(document, "b"), b"?");
    assert_eq!(sol::field(document, "d"), b"?");
    assert_eq!(sol::field(b"{", "a"), b"?");
    assert_eq!(rewrite(document, &parse(document).unwrap()),
        br#"{"a":"first","b":2,"a":"\ud800","c":"c","\ud800":"lone"}"#);
    assert_eq!(String::from_utf8(sol::sample()).unwrap(),
        r#"{"a":[],"b":{},"c":[null,true,false,1.5,"x"],"d":{"e":[1,2]}}"#);
    assert_eq!(sol::number(f64::NAN), b"null");
    assert_eq!(sol::number(f64::INFINITY), b"null");
    assert_eq!(sol::number(f64::NEG_INFINITY), b"null");
    assert_eq!(sol::number(-0.0), b"0");
    assert_eq!(parse(b""), Err((5, 0)));
    assert_eq!(parse(b"\xef\xbb\xbf1"), Err((6, 0)));
    assert_eq!(parse(b"\"\xed\xa0\x80\""), Err((4, 1)), "a raw surrogate is not UTF-8");
}

/// push_wtf8 over bytes that are no string: it must not stop, and writes a quoted text with no control byte.
fn arbitrary_bytes() {
    let mut state = 0x9E3779B97F4A7C15u64;
    let alphabet = *b"a\"\\\x00\x1f\x7f\x80\x9f\xa0\xbf\xc3\xed\xf0\xff";
    for size in 0..4000 {
        let data: Vec<u8> = (0..size % 41)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                alphabet[(state % alphabet.len() as u64) as usize]
            })
            .collect();
        let out = sol::quote(&data);
        assert!(out.len() >= 2 && out.len() <= 6 * data.len() + 2);
        assert!(out[0] == b'"' && out[out.len() - 1] == b'"' && out.iter().all(|&byte| byte >= 32));
    }
}

/// No nesting limit, on a thread whose stack could not hold one frame per level.
fn deep() {
    const LEVELS: usize = 2_000_000;
    let shapes: &[(&str, &str, &str, i64)] = &[("[", "", "]", 1), ("{\"k\":", "1", "}", 2), ("[{\"k\":[", "", "]}]", 0)];
    for &(open, middle, close, per_level) in shapes {
        let document = [open.repeat(LEVELS).as_str(), middle, close.repeat(LEVELS).as_str()].concat().into_bytes();
        let tape = parse(&document).unwrap();
        let records = (tape.len() / WIDTH) as i64;
        assert_eq!(tape[3], records, "the root ends after the last record");
        if per_level > 0 {
            assert_eq!(records, per_level * LEVELS as i64 + middle.len() as i64);
        }
        assert!(rewrite(&document, &tape) == document);
        compare_entries(&document, &Ok(tape));
        let unclosed = open.repeat(LEVELS).into_bytes();
        assert_eq!(parse(&unclosed), Err((5, unclosed.len() as i64)));
        compare_entries(&unclosed, &Err((5, unclosed.len() as i64)));
        assert_eq!(sol::parse_counted(&document)[..2], [0, 3]);
    }
}

/// Documents above the former 32 MiB limit, and both sides of the 300 MiB one.
fn large() {
    let item = format!("\"{}\"", "a".repeat(61));
    let count = 33 * MIB / (item.len() + 1) + 1;
    let many = format!("[{}]", vec![item.as_str(); count].join(",")).into_bytes();
    assert!(many.len() > 33 * MIB);
    let tape = parse(&many).unwrap();
    assert_eq!((tape.len() / WIDTH, tape[5]), (count + 1, count as i64));
    assert!(rewrite(&many, &tape) == many);
    compare_entries(&many, &Ok(tape));
    let mut whole = vec![b'a'; 300 * MIB + 1];
    whole[..6].copy_from_slice(br#"{"k":""#);
    whole[300 * MIB - 2..].copy_from_slice(b"\"} ");
    for over in [parse(&whole), unpack(sol::parse_mode(&whole, true)), unpack(sol::parse_object_line(&whole))] {
        assert_eq!(over, Err((1, 0)));
    }
    whole.truncate(300 * MIB);
    let tape = parse(&whole).unwrap();
    assert_eq!(tape[..6], [6, 0, 300 * MIB as i64, 3, -1, 1]);
    assert_eq!(tape[12..], [4, 5, 300 * MIB as i64 - 1, 3, 0, 1]);
    compare_entries(&whole, &Ok(tape));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    fixed_expectations();
    arbitrary_bytes();
    documents(&args[1], &args[2]);
    numbers(&args[3], &args[4]);
    std::thread::Builder::new().stack_size(128 * 1024).spawn(deep).unwrap().join().unwrap();
    large();
    println!("fixed, deep and large documents ok");
}
