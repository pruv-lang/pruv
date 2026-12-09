#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{IssueRead, ListRead};

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    // `s<hex>` (a text, `s` alone is empty).
    fn text(&mut self) -> String { let w = self.token(); assert!(w.starts_with('s')); unhex(&w[1..]) }
    // `~` (none) or a text.
    fn opt(&mut self) -> Option<String> {
        let w = self.token();
        if w == "~" { None } else { assert!(w.starts_with('s')); Some(unhex(&w[1..])) }
    }
    fn int(&mut self) -> i64 { self.token().parse().unwrap() }
}

fn unhex(word: &str) -> String {
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2 + 1);
    out.push('s');
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// JSON.stringify of a string.
fn quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn names_json(out: &mut String, names: &[String]) {
    out.push('[');
    for (i, n) in names.iter().enumerate() {
        if i > 0 { out.push(','); }
        quoted(out, n);
    }
    out.push(']');
}

// JSON.stringify(issues) in readIssues' key order.
fn issues_json(issues: &[sol::IssueSummary]) -> String {
    let mut out = String::from("[");
    for (i, s) in issues.iter().enumerate() {
        if i > 0 { out.push(','); }
        write!(out, "{{\"number\":{},\"title\":", s.number).unwrap();
        quoted(&mut out, &s.title);
        out.push_str(",\"labels\":");
        names_json(&mut out, &s.labels);
        out.push_str(",\"assignees\":");
        names_json(&mut out, &s.assignees);
        out.push_str(",\"author\":");
        quoted(&mut out, &s.author);
        out.push_str(",\"updatedAt\":");
        quoted(&mut out, &s.updated_at);
        out.push_str(",\"url\":");
        quoted(&mut out, &s.url);
        out.push('}');
    }
    out.push(']');
    out
}

// JSON.stringify(issue) in readIssue's key order.
fn issue_json(d: &sol::IssueDetail) -> String {
    let mut out = String::new();
    write!(out, "{{\"number\":{},\"title\":", d.number).unwrap();
    quoted(&mut out, &d.title);
    out.push_str(",\"body\":");
    quoted(&mut out, &d.body);
    write!(out, ",\"truncated\":{},\"author\":", d.truncated).unwrap();
    quoted(&mut out, &d.author);
    out.push_str(",\"url\":");
    quoted(&mut out, &d.url);
    out.push_str(",\"state\":");
    quoted(&mut out, &d.state);
    out.push('}');
    out
}

// Wire (texts as Tokens::text, optional texts as Tokens::opt):
//   `Q search`        issue_query                  -> `~` | the query
//   `L stdout`        read_issues                  -> `U` | `N` | `I` + issues JSON
//   `V number stdout` read_issue                   -> `B` | `U` | `X` | `F` + issue JSON
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "Q" => {
            let search = t.opt();
            sol::issue_query(&search).map_or("~".to_string(), |q| hex(&q))
        }
        "L" => {
            let stdout = t.text();
            let read = sol::read_issues(&stdout);
            match read.read {
                ListRead::Unparsed => "U".to_string(),
                ListRead::NotArray => "N".to_string(),
                ListRead::Issues => format!("I{}", hex(&issues_json(&read.issues))),
            }
        }
        "V" => {
            let number = t.int();
            let stdout = t.text();
            match sol::read_issue(&stdout, number) {
                IssueRead::BadNumber => "B".to_string(),
                IssueRead::Unparsed => "U".to_string(),
                IssueRead::NotIssue => "X".to_string(),
                IssueRead::Found(d) => format!("F{}", hex(&issue_json(&d))),
            }
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

fn json_string(text: &str) -> String { let mut s = String::new(); quoted(&mut s, text); s }

// A search text of about `units` UTF-16 units with padding spaces, quotes and multi-byte / astral chars.
fn query_text(units: usize, salt: usize) -> String {
    let mut out = String::from(if salt % 3 == 0 { "  \u{a0}" } else { "" });
    let mut n = 0;
    let mut i = salt;
    while n < units {
        let piece = match i % 6 {
            0 => "label:bug ",
            1 => "\u{d14c}\u{c2a4}\u{d2b8} ",
            2 => "is:open \"retry\" ",
            3 => "\u{1f600}",
            4 => "author:me ",
            _ => "sort:updated-desc ",
        };
        out.push_str(piece);
        n += piece.encode_utf16().count();
        i += 1;
    }
    if salt % 2 == 0 { out.push_str(" \t\u{3000}"); }
    out
}

fn body_text(chars: usize, salt: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut i = salt;
    while n < chars {
        let piece = match i % 5 {
            0 => "Steps to reproduce: open the \"chat\" pane; see line 12.\n",
            1 => "\u{c774} \u{bd80}\u{bd84}\u{c740} \u{d14c}\u{c2a4}\u{d2b8}\u{ac00} \u{d544}\u{c694}\u{d574}. ",
            2 => "```ts\nconst x = a\t?? b;\n```\n",
            3 => "\u{1f44d} same here ",
            _ => "Expected: no crash. Actual: `TypeError` in the handler. ",
        };
        out.push_str(piece);
        n += piece.encode_utf16().count();
        i += 1;
    }
    out
}

// The gh issue list --json reply: `n` issues of `labels` labels and `assignees` assignees (gh's full records).
fn list_reply(n: usize, labels: usize, assignees: usize, salt: usize) -> String {
    let mut out = String::from("[");
    for i in 0..n {
        if i > 0 { out.push(','); }
        write!(out, "{{\"number\":{},\"title\":{},\"labels\":[", 1000 + i, json_string(&body_text(60 + i % 17, salt + i))).unwrap();
        for k in 0..labels {
            if k > 0 { out.push(','); }
            write!(out, "{{\"id\":\"LA_{}\",\"name\":\"label-{}\",\"description\":\"\",\"color\":\"d73a4a\"}}", i * 7 + k, (i + k) % 11).unwrap();
        }
        out.push_str("],\"assignees\":[");
        for k in 0..assignees {
            if k > 0 { out.push(','); }
            write!(out, "{{\"id\":\"U_{}\",\"login\":\"dev{}\",\"name\":\"Dev {}\",\"is_bot\":false}}", i + k, (i + k) % 13, k).unwrap();
        }
        write!(out, "],\"author\":{{\"id\":\"U_{}\",\"is_bot\":false,\"login\":\"user{}\",\"name\":\"User {}\"}},\"updatedAt\":\"2026-12-0{}T09:00:00Z\",\"url\":\"https://github.com/o/r/issues/{}\"}}",
               i, i % 9, i % 9, 1 + i % 9, 1000 + i).unwrap();
    }
    out.push(']');
    out
}

// The gh issue view --json reply with a body of about `chars` units.
fn view_reply(number: usize, chars: usize, salt: usize) -> String {
    format!("{{\"number\":{},\"title\":{},\"body\":{},\"author\":{{\"login\":\"user{}\"}},\"url\":\"https://github.com/o/r/issues/{}\",\"state\":\"OPEN\"}}",
            number, json_string(&body_text(80, salt)), json_string(&body_text(chars, salt)), salt % 9, number)
}

fn issues_sum(read: &sol::IssuesRead) -> usize {
    read.issues.iter().map(|s| s.number + s.title.len() + s.labels.len() + s.assignees.len() + s.author.len() + s.url.len()).sum::<usize>()
}

fn detail_sum(read: &IssueRead) -> usize {
    match read { IssueRead::Found(d) => d.number + d.title.len() + d.body.len() + usize::from(d.truncated) + d.url.len(), _ => 0 }
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // issue_query S: 1e6 queries of 0-300 units (padded, multi-byte, some without a search).
    let queries: Vec<Option<String>> = (0..64).map(|i| if i % 16 == 15 { None } else { Some(query_text(i * 5 % 301, i)) }).collect();
    cell("issue_query S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += black_box(sol::issue_query(black_box(&queries[i % 64]))).map_or(7, |q| q.len());
        }
        sum
    });
    // read_issues M: 1e4 reads of 2 replies of 50 issues x 5 labels x 3 assignees.
    let lists: Vec<String> = (0..2).map(|s| list_reply(50, 5, 3, s)).collect();
    cell("read_issues M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            sum += issues_sum(&black_box(sol::read_issues(black_box(&lists[i % 2]))));
        }
        sum
    });
    // read_issues L: 50 reads of a reply of 2000 issues x 5 labels x 3 assignees.
    let big_list = list_reply(2000, 5, 3, 0);
    cell("read_issues L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..50usize {
            sum += issues_sum(&black_box(sol::read_issues(black_box(&big_list))));
        }
        sum
    });
    // read_issue M: 1e4 reads of 2 replies with a 10 KiB body (one just over the 10000-unit cut).
    let views: Vec<(i64, String)> = (0..2).map(|s| (7 + s as i64, view_reply(7 + s, 10_240, s))).collect();
    cell("read_issue M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            let (number, text) = &views[i % 2];
            sum += detail_sum(&black_box(sol::read_issue(black_box(text), *number)));
        }
        sum
    });
    // read_issue L: 50 reads of a reply with a 1 MiB body.
    let big_view = view_reply(9, 1024 * 1024, 3);
    cell("read_issue L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..50usize {
            sum += detail_sum(&black_box(sol::read_issue(black_box(&big_view), 9)));
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
