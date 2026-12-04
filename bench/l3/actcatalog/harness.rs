#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-ER harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on the smoke
// cells. The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex. The lines are the host
// prep judge.mjs writes (README.md "Cases"):
//   I name n names..                        -> action_index
//   S ko has_described has_english has_doc  -> summary_pick
//   B channel kind table_view               -> base_code
//   G channel ai kind table_view eff_read eff_change
//                                           -> screen_grade, base_code, entry_effect: `<grade>:<effect>`
//   O name f0..f29 code status error save_kind outcome n actions..
//                                           -> outcome_code
//   F query limit n (name text keys channel described)..
//                                           -> find_order: indexes joined with ',' or '-'
// find_order returns Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both are read through `as_slice()`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn int(w: &str) -> i64 { w.parse().unwrap() }

struct Fc { query: String, limit: i64, names: Vec<String>, texts: Vec<String>, keys: Vec<String>, channels: Vec<i64>,
            described: Vec<i64> }

fn parse_f(w: &[&str]) -> Fc {
    let n = int(w[3]) as usize;
    let mut x = Fc { query: unhex(w[1]), limit: int(w[2]), names: vec![], texts: vec![], keys: vec![], channels: vec![],
                     described: vec![] };
    for e in 0..n {
        let b = 4 + 5 * e;
        x.names.push(unhex(w[b]));
        x.texts.push(unhex(w[b + 1]));
        x.keys.push(unhex(w[b + 2]));
        x.channels.push(int(w[b + 3]));
        x.described.push(int(w[b + 4]));
    }
    x
}

macro_rules! lane {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        match w[0] {
            "I" => {
                let n = int(w[2]) as usize;
                let names: Vec<String> = (0..n).map(|i| unhex(w[3 + i])).collect();
                $m::action_index(&names, &unhex(w[1])).to_string()
            }
            "S" => $m::summary_pick(w[1] == "1", w[2] == "1", w[3] == "1", w[4] == "1").to_string(),
            "B" => $m::base_code(int(w[1]), &unhex(w[2]), w[3] == "1").to_string(),
            "G" => {
                let ch = int(w[1]);
                let base = $m::base_code(ch, &unhex(w[3]), w[4] == "1");
                let grade = $m::screen_grade(ch, &unhex(w[2]));
                let eff = $m::entry_effect(grade, if base == 0 { int(w[5]) } else { int(w[6]) });
                format!("{grade}:{eff}")
            }
            "O" => {
                let f: Vec<i64> = (0..30).map(|i| int(w[2 + i])).collect();
                let s: Vec<String> = (0..5).map(|i| unhex(w[32 + i])).collect();
                let n = int(w[37]) as usize;
                let actions: Vec<String> = (0..n).map(|i| unhex(w[38 + i])).collect();
                $m::outcome_code(&unhex(w[1]), &f, &s[0], &s[1], &s[2], &s[3], &s[4], &actions).to_string()
            }
            "F" => {
                let x = parse_f(w);
                let r = $m::find_order(&x.query, &x.names, &x.texts, &x.keys, &x.channels, &x.described, x.limit);
                let r = r.as_slice();
                if r.is_empty() { "-".to_string() } else { r.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",") }
            }
            _ => panic!("bad case {}", w[0]),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", lane!(hand, &w), lane!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const CHANNELS: [&str; 15] = ["request", "changes", "bridge", "project-files", "common-memory", "memory", "common-rules",
    "project-rules", "comments", "coedit", "notes", "boards", "history", "app", "screen"];
const WORDS: [&str; 24] = ["list", "read", "set", "delete", "session", "task", "rename", "move", "board", "note", "file",
    "commit", "rule", "memory", "search", "open", "status", "theme", "remote", "device", "share", "trash", "draft", "view"];

// A catalog like the real one (~400 entries over 15 channels): `channel.word-word[-n]`, a lower-case describe text of
// 6..15 words, 0..3 param keys, about half described.
struct Cat { names: Vec<String>, texts: Vec<String>, keys: Vec<String>, channels: Vec<i64>, described: Vec<i64> }

fn catalog(n: usize, s: &mut u64) -> Cat {
    let mut c = Cat { names: vec![], texts: vec![], keys: vec![], channels: vec![], described: vec![] };
    for e in 0..n {
        let r = xs(s);
        let ch = (r % 15) as usize;
        let name = format!("{}.{}-{}-{}", CHANNELS[ch], WORDS[(r >> 8) as usize % 24], WORDS[(r >> 16) as usize % 24], e);
        let tw = 6 + (r >> 24) as usize % 10;
        let text = (0..tw).map(|_| WORDS[xs(s) as usize % 24]).collect::<Vec<_>>().join(" ");
        let kn = (r >> 32) as usize % 4;
        let keys = (0..kn).map(|_| WORDS[xs(s) as usize % 24]).collect::<Vec<_>>().join(" ");
        c.names.push(name);
        c.texts.push(text);
        c.keys.push(keys);
        c.channels.push(ch as i64);
        c.described.push(((r >> 40) % 2) as i64);
    }
    c
}

// 1,000 queries of 1..3 words, some with a hyphen compound or a dot, 1/20 empty (the round-robin path).
fn queries(s: &mut u64) -> Vec<String> {
    (0..1000).map(|i| {
        if i % 20 == 0 { return String::new(); }
        let r = xs(s);
        let k = 1 + (r % 3) as usize;
        (0..k).map(|j| {
            let a = WORDS[(xs(s) as usize) % 24];
            if j == 0 && r % 5 == 0 { format!("{}-{}", a, WORDS[(r >> 20) as usize % 24]) }
            else if j == 0 && r % 7 == 0 { format!("{}.{}", CHANNELS[(r >> 30) as usize % 15], a) } else { a.to_string() }
        }).collect::<Vec<_>>().join(" ")
    }).collect()
}

// 100,000 outcome records over the dispatch names (field vectors as the host reads them).
struct Out { names: Vec<String>, f: Vec<Vec<i64>>, s: Vec<[String; 5]>, actions: Vec<Vec<String>> }

const ONAMES: [&str; 12] = ["screen.view-open", "request.task-dry-run", "app.remote-device-rename", "history.remove-unused-files",
    "app.capture-shortcut-set", "coedit.push", "common-rules.save", "project-files.trash", "boards.board-move",
    "request.account-reset-credit", "notes.note-save", "changes.commit"];
const OWORDS: [&str; 8] = ["done", "scheduled", "conflict", "rolled-back", "unknown", "reset", "noCredit", "other"];

fn outcomes(s: &mut u64) -> Out {
    let mut o = Out { names: vec![], f: vec![], s: vec![], actions: vec![] };
    for _ in 0..100_000 {
        let r = xs(s);
        let mut f = vec![0i64; 30];
        f[0] = (r % 16 != 0) as i64;
        f[1] = ((r >> 4) % 9 == 0) as i64;
        f[2] = ((r >> 6) % 3 == 0) as i64;
        f[3] = ((r >> 10) % 11 == 0) as i64;
        f[4] = ((r >> 12) % 2) as i64;
        f[5] = ((r >> 13) % 2) as i64;
        f[10] = ((r >> 14) % 4) as i64;
        f[11] = ((r >> 16) % 4) as i64 - 1;
        f[13] = ((r >> 18) % 4) as i64;
        f[15] = ((r >> 20) % 2) as i64;
        f[17] = ((r >> 21) % 3) as i64 - 1;
        f[18] = ((r >> 23) % 3) as i64;
        f[19] = ((r >> 25) % 2) as i64;
        f[21] = ((r >> 26) % 4) as i64;
        f[22] = ((r >> 28) % 3) as i64 - 1;
        f[23] = ((r >> 30) % 4) as i64;
        f[24] = ((r >> 32) % 3) as i64 - 1;
        f[29] = ((r >> 34) % 4 != 0) as i64;
        let w = |k: u64| OWORDS[((r >> k) % 8) as usize].to_string();
        o.names.push(ONAMES[((r >> 36) % 12) as usize].to_string());
        o.f.push(f);
        o.s.push([if (r >> 40) % 2 == 0 { "hidden".to_string() } else { "unconfirmed".to_string() },
                  if (r >> 41) % 2 == 0 { "started".to_string() } else { "accepted".to_string() },
                  if (r >> 42) % 3 == 0 { String::new() } else { "boom".to_string() }, w(43), w(46)]);
        o.actions.push((0..((r >> 49) % 4)).map(|k| ["same", "skipped", "drift", "written"][((r >> (51 + k)) % 4) as usize].to_string()).collect());
    }
    o
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().enumerate().map(|(i, &x)| (x as u64 + 1).wrapping_mul(i as u64 + 7)).sum() }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::new();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let mut s = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        s = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{s}}}", median(times));
}

macro_rules! find_lane {
    ($m:ident, $c:expr, $q:expr) => {{
        let (c, q): (&Cat, &Vec<String>) = (black_box($c), black_box($q));
        let mut t = 0u64;
        for x in q.iter() {
            t = t.wrapping_add(sum($m::find_order(x, &c.names, &c.texts, &c.keys, &c.channels, &c.described, 20).as_slice()));
        }
        t
    }};
}

fn perf(rounds: usize) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let q = queries(&mut s);
    for n in [400usize, 4000] {
        let c = catalog(n, &mut s);
        time("find_hand", n, rounds, &|| find_lane!(hand, &c, &q));
        time("find_pruv", n, rounds, &|| find_lane!(sol, &c, &q));
    }
    let o = outcomes(&mut s);
    macro_rules! out_lane {
        ($m:ident) => {{
            let o = black_box(&o);
            let mut t = 0u64;
            for i in 0..o.names.len() {
                let x = &o.s[i];
                t = t.wrapping_mul(7).wrapping_add($m::outcome_code(&o.names[i], &o.f[i], &x[0], &x[1], &x[2], &x[3], &x[4],
                    &o.actions[i]) as u64);
            }
            t
        }};
    }
    time("outcome_hand", 100_000, rounds, &|| out_lane!(hand));
    time("outcome_pruv", 100_000, rounds, &|| out_lane!(sol));
    let c = catalog(400, &mut s);
    let look: Vec<String> = (0..100_000).map(|i| if i % 10 == 0 { format!("app.missing-{i}") } else {
        c.names[(xs(&mut s) % 400) as usize].clone() }).collect();
    macro_rules! idx_lane {
        ($m:ident) => {{
            let (c, l) = (black_box(&c), black_box(&look));
            let mut t = 0u64;
            for x in l.iter() { t = t.wrapping_mul(31).wrapping_add($m::action_index(&c.names, x) as u64); }
            t
        }};
    }
    time("index_hand", 100_000, rounds, &|| idx_lane!(hand));
    time("index_pruv", 100_000, rounds, &|| idx_lane!(sol));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
