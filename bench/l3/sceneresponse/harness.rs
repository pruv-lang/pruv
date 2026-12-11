#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::collections::BTreeMap;
use std::io::{self, BufRead};

fn response(decision: hand::Decision, size: i64, profile: u8) -> String {
    let mut raw = Vec::<(&str, String)>::new();
    let mut set = |key, value| {
        if let Some(entry) = raw.iter_mut().find(|(existing, _)| *existing == key) {
            entry.1 = value;
        } else {
            raw.push((key, value));
        }
    };
    set("Cache-Control", "no-store".into());
    set("X-Scene-Test", "keep".into());
    match profile {
        1 => {
            set("Content-Type", "background/type".into());
            set("Accept-Ranges", "none".into());
            set("Content-Length", "17".into());
            set("Content-Range", "background".into());
        }
        2 => {
            set("content-type", "lower/type".into());
            set("Content-Type", "title/type".into());
            set("content-range", "lower-range".into());
            set("Content-Range", "title-range".into());
        }
        _ => {}
    }
    if decision.content_type {
        set("Content-Type", "video/webm".into());
    }
    if decision.accept_ranges {
        set("Accept-Ranges", "bytes".into());
    }
    if decision.content_length {
        set("Content-Length", decision.length.to_string());
    }
    if decision.content_range {
        let value = match decision.bounds {
            Some(b) => format!("bytes {}-{}/{size}", b.start, b.end),
            None => format!("bytes */{size}"),
        };
        set("Content-Range", value);
    }
    let mut headers = BTreeMap::<String, String>::new();
    for (name, value) in raw {
        headers.entry(name.to_ascii_lowercase())
            .and_modify(|previous| { previous.push_str(", "); previous.push_str(&value); })
            .or_insert(value);
    }
    let headers = headers.into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";");
    let (body, call) = match decision.handle {
        hand::Handle::Close => (0, "close".into()),
        hand::Handle::FullStream => (1, "stream({})".into()),
        hand::Handle::BoundedStream => {
            let b = decision.bounds.unwrap();
            (1, format!("stream({},{})", b.start, b.end))
        }
    };
    format!("{}|{body}|{headers}|{call}", decision.status)
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let head = words.next().unwrap() == "1";
        let size = words.next().unwrap().parse().unwrap();
        let profile = words.next().unwrap().parse().unwrap();
        let present = words.next().unwrap() == "1";
        let hex = words.next().unwrap();
        let bytes: Vec<u8> = if hex == "-" { vec![] } else {
            (0..hex.len()).step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
        };
        let header = std::str::from_utf8(&bytes).unwrap();
        let hand_range = match hand::byte_range(header, present, size) {
            hand::Range::Full => "full".into(),
            hand::Range::Bad => "bad".into(),
            hand::Range::Partial(b) => format!("partial {} {}", b.start, b.end),
        };
        let oracle_range = match sol::byte_range(header, present, size) {
            sol::Range::Full => "full".into(),
            sol::Range::Bad => "bad".into(),
            sol::Range::Partial(b) => format!("partial {} {}", b.start, b.end),
        };
        let response = response(hand::serve_byte_range(header, present, size, head), size, profile);
        println!("{hand_range}\t{oracle_range}\t{response}");
    }
}
