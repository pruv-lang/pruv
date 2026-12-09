#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Drawn, Lang};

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
    fn int(&mut self) -> usize { self.token().parse().unwrap() }
    fn lang(&mut self) -> Lang { match self.token() { "K" => Lang::Ko, "E" => Lang::En, w => panic!("language {w}") } }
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

// Wire (texts as Tokens::text, optional texts as Tokens::opt; the translation table is `n` then `n` key / value texts):
//   `P name params n (k v)* lang depth variants create_session`  compact_params   -> the JSON text
//   `D result lang`                                              outcome_detail   -> `~` | the text
//   `N result note notice`                                       draw_result_notes -> the JSON text
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "P" => {
            let name = t.text();
            let params = t.text();
            let n = t.int();
            let mut english: HashMap<String, String> = HashMap::new();
            for _ in 0..n { let k = t.text(); let v = t.text(); english.insert(k, v); }
            let lang = t.lang();
            let depth = t.int();
            let variants = t.int() == 1;
            let create_session = t.opt();
            hex(&sol::compact_params(&name, &params, &english, lang, depth, variants, &create_session))
        }
        "D" => {
            let result = t.text();
            let lang = t.lang();
            sol::outcome_detail(&result, lang).map_or("~".to_string(), |d| hex(&d))
        }
        "N" => {
            let result = t.text();
            let drawn = Drawn { note: t.opt(), notice: t.opt() };
            hex(&sol::draw_result_notes(&result, &drawn))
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

// One parameter schema: `level` levels of nested `properties` (width 1), a description with a doc reference, `required`,
// and at the leaf an enum of 20 values.
fn schema(level: usize, salt: usize, out: &mut String) {
    write!(out, "{{\"type\":\"object\",\"description\":{},\"required\":[\"a\",\"b\"]", json_string(&format!("한글 설명 {salt} (같은 문서 docs/{salt}.md) 과 더 긴 설명입니다 with text"))).unwrap();
    if level > 0 {
        out.push_str(",\"properties\":{\"a\":");
        schema(level - 1, salt + 1, out);
        out.push_str(",\"b\":{\"type\":\"string\",\"minLength\":1}}");
    } else {
        out.push_str(",\"enum\":[");
        for k in 0..20 { if k > 0 { out.push(','); } write!(out, "\"value-{}-{}\"", salt, k).unwrap(); }
        out.push_str("],\"items\":[1,2,3]");
    }
    out.push('}');
}

fn params_text(props: usize, level: usize, salt: usize) -> String {
    let mut out = String::from("{\"properties\":{");
    for i in 0..props {
        if i > 0 { out.push(','); }
        write!(out, "\"field{i}\":").unwrap();
        schema(level, salt + i, &mut out);
    }
    out.push_str("},\"required\":[\"field0\",\"field1\"],\"variants\":[{\"required\":[\"field0\"]},{\"required\":[\"field1\"]}]}");
    out
}

fn english_table(props: usize, level: usize, salt: usize) -> HashMap<String, String> {
    let mut table = HashMap::new();
    for i in 0..props * (level + 1) {
        let n = salt + i;
        table.insert(format!("한글 설명 {n} (같은 문서 docs/{n}.md) 과 더 긴 설명입니다 with text"), format!("English text {n} (docs/{n}.md)"));
    }
    table
}

fn detail_reply(units: usize, conflicts: usize) -> String {
    let mut message = String::from("  merge failed:  ");
    while message.len() < units { message.push_str("CONFLICT in src/a.ts\n\t\u{a0}충돌 "); }
    let list: Vec<String> = (0..conflicts).map(|i| format!("\"f{i}.ts\"")).collect();
    format!("{{\"ok\":false,\"message\":{},\"conflicts\":[{}]}}", json_string(&message), list.join(","))
}

fn notes_reply(bytes: usize) -> String {
    let filler = "x".repeat(bytes);
    format!("{{\"ok\":true,\"note\":\"n\",\"noteI18n\":{{\"key\":\"k\"}},\"data\":{},\"notice\":\"m\",\"noticeI18n\":{{\"key\":\"j\"}}}}", json_string(&filler))
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // compact_params M: 1e4 calls of a 40-property schema, 3 levels deep, 20-value enums.
    let medium = params_text(40, 3, 0);
    let table = english_table(40, 3, 0);
    cell("compact_params M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize {
            let lang = if i % 2 == 0 { Lang::Ko } else { Lang::En };
            sum += black_box(sol::compact_params(black_box("agent.run"), black_box(&medium), &table, lang, 3, true, &None)).len();
        }
        sum
    });
    // compact_params L: 1000 calls of 8 properties nested 12 levels (PARAM_DEPTH_FULL).
    let deep = params_text(8, 12, 7);
    let deep_table = english_table(8, 12, 7);
    cell("compact_params L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..1000usize {
            sum += black_box(sol::compact_params(black_box("agent.run"), black_box(&deep), &deep_table, Lang::En, 12, true, &None)).len();
        }
        sum
    });
    // outcome_detail S: 1e6 calls of a 200-byte reply.
    let replies: Vec<String> = (0..8).map(|i| detail_reply(200, i % 4)).collect();
    cell("outcome_detail S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += black_box(sol::outcome_detail(black_box(&replies[i % 8]), if i % 2 == 0 { Lang::Ko } else { Lang::En })).map_or(7, |d| d.len());
        }
        sum
    });
    // draw_result_notes M: 1e4 calls of a 64 KiB reply with both notes.
    let big = notes_reply(64 * 1024);
    let drawn = Drawn { note: Some("drawn note".to_string()), notice: Some("다시 그린 안내".to_string()) };
    cell("draw_result_notes M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..10_000usize { sum += black_box(sol::draw_result_notes(black_box(&big), &drawn)).len(); }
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
