#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EG harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Strings come as `x<hex of UTF-8>` (judge.mjs). Each
// case runs one host composition below with the hand pieces and again with the Pruv pieces, so both lanes see the
// same host (fs, join, relative are host answers or the in-memory tree of the case).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }

fn enc_hand(v: &str) -> String { hand::encode_uri(v) }
fn enc_pruv(v: &str) -> String { @ENC@ }

// The in-memory tree of an E case: path -> (kind, children in order). join is posix with normalized inputs.
struct Fs { map: HashMap<String, (u8, Vec<String>)> }
impl Fs {
    fn new(entries: &[(u8, String)]) -> Fs {
        let mut map: HashMap<String, (u8, Vec<String>)> = HashMap::new();
        for (k, p) in entries {
            map.insert(p.clone(), (*k, Vec::new()));
            let cut = p.rfind('/').unwrap();
            let parent = if cut == 0 { "/".to_string() } else { p[..cut].to_string() };
            if let Some(e) = map.get_mut(&parent) { e.1.push(p[cut + 1..].to_string()); }
        }
        Fs { map }
    }
    fn exists(&self, p: &str) -> bool { self.map.contains_key(p) }
    fn is_file(&self, p: &str) -> bool { self.map.get(p).is_some_and(|e| e.0 == b'f') }
    fn readdir(&self, d: &str) -> Option<Vec<(String, bool, bool)>> {
        let e = self.map.get(d)?;
        if e.0 != b'd' { return None; }
        Some(e.1.iter().map(|n| { let k = self.map[&join(d, n)].0; (n.clone(), k == b'd', k == b'f') }).collect())
    }
}
fn join(dir: &str, name: &str) -> String {
    if name.is_empty() { return dir.to_string(); }
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}

// pathInTexts with the host steps (decodeURI answer passed in; resolve / fileURLToPath stay with the host): the
// outcome the judge records, `invalid`, `notfound`, `2`, `4` or `<kind>:x<argument the host would resolve>`.
macro_rules! reply_path {
    ($m:ident, $name:ident) => {
        fn $name(texts: &Vec<String>, value: &str, decoded: &str, plat: i64) -> String {
            if !$m::path_value_ok(value) { return "invalid".into(); }
            let i = $m::find_text(texts, value, decoded);
            if i < 0 { return "notfound".into(); }
            let lit = if $m::literal_is_value(&texts[i as usize], value) { value } else { decoded };
            let k = $m::path_kind(lit, plat);
            match k {
                2 | 4 => k.to_string(),
                3 => format!("3:{}", hex(&lit[2..])),
                _ => format!("{k}:{}", hex(lit)),
            }
        }
    };
}
reply_path!(hand, reply_path_hand);
reply_path!(sol, reply_path_pruv);

// replyPathElsewhere with the host walk (readdir, lstat, join) around the decision pieces.
macro_rules! elsewhere {
    ($m:ident, $name:ident) => {
        fn $name(abs: &str, project: &str, rel: &str, roots: &Vec<String>, fs: &Fs) -> String {
            if $m::elsewhere_code(fs.exists(abs), rel, 1) != 2 { return abs.to_string(); }
            for root in roots.iter() {
                let hit = join(root, rel);
                if fs.is_file(&hit) { return hit; }
            }
            let parts = $m::rel_parts(rel);
            if parts.is_empty() { return abs.to_string(); }
            struct Walk<'a> { fs: &'a Fs, parts: &'a Vec<String>, left: i64, best: Option<String>, score: i64, tie: bool }
            fn walk(w: &mut Walk, dir: &str, depth: i64) {
                if !$m::walk_enter(depth, w.left) { return; }
                let Some(entries) = w.fs.readdir(dir) else { return };
                for (name, is_dir, is_file) in entries {
                    w.left -= 1;
                    let full = join(dir, &name);
                    match $m::entry_code(w.left, is_dir, is_file, &name, &w.parts[w.parts.len() - 1]) {
                        0 => return,
                        1 => walk(w, &full, depth + 1),
                        3 => {
                            let score = $m::suffix_score(&full, w.parts);
                            let best = w.best.clone().unwrap_or_default();
                            match $m::best_code(score, w.best.is_some(), w.score, &full, &best) {
                                1 => { w.best = Some(full); w.score = score; w.tie = false; }
                                2 => w.tie = true,
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            let mut w = Walk { fs, parts: &parts, left: $m::walk_budget(), best: None, score: 0, tie: false };
            for root in $m::walk_roots(roots, project).iter() { walk(&mut w, root, 0); }
            if $m::suffix_verdict(w.left, w.best.is_some(), w.tie, parts.len() as i64, w.score) == 1 {
                return w.best.unwrap();
            }
            abs.to_string()
        }
    };
}
elsewhere!(hand, elsewhere_hand);
elsewhere!(sol, elsewhere_pruv);

fn list(v: Vec<String>) -> String { if v.is_empty() { "-".into() } else { v.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",") } }
fn b(x: bool) -> String { (x as i64).to_string() }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').filter(|s| !s.is_empty()).collect();
    match w[0] {
        "A" => { let (t, f) = (unhex(w[1]), unhex(w[2])); format!("{}|{}", b(hand::appears_as_path(&t, &f)), b(sol::appears_as_path(&t, &f))) }
        "U" => { let v = unhex(w[1]); format!("{}|{}", hex(&enc_hand(&v)), hex(&enc_pruv(&v))) }
        "O" => {
            let (p, r) = (w[1].parse().unwrap(), unhex(w[2]));
            format!("{}|{}", b(hand::outside_rel(&r, p)), b(sol::outside_rel(&r, p)))
        }
        "P" => {
            let p: i64 = w[1].parse().unwrap();
            let (v, d) = (unhex(w[2]), unhex(w[3]));
            let texts: Vec<String> = w[4..].iter().map(|x| unhex(x)).collect();
            format!("{}|{}", reply_path_hand(&texts, &v, &d, p), reply_path_pruv(&texts, &v, &d, p))
        }
        "R" => {
            let project = unhex(w[1]);
            let roots: Vec<String> = w[2..].iter().map(|x| unhex(x)).collect();
            format!("{}|{}", list(hand::reply_path_roots(&roots, &project)), list(sol::reply_path_roots(&roots, &project)))
        }
        "E" => {
            let (abs, project, rel) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            let n: usize = w[4].parse().unwrap();
            let roots: Vec<String> = w[5..5 + n].iter().map(|x| unhex(x)).collect();
            let entries: Vec<(u8, String)> = w[5 + n..].iter().map(|x| (x.as_bytes()[0], unhex(&x[1..]))).collect();
            let fs = Fs::new(&entries);
            format!("{}|{}", hex(&elsewhere_hand(&abs, &project, &rel, &roots, &fs)),
                hex(&elsewhere_pruv(&abs, &project, &rel, &roots, &fs)))
        }
        op => panic!("unknown op {op}"),
    }
}

// Deterministic perf input. Cells (smoke): `appears` M 1,000 / L 100,000 calls over 4 KB texts; `encode` L 100,000
// values; `roots` L 10,000 calls over 20 roots. `n` is the number of calls.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const WORDS: [&str; 12] = ["src/", "docs/", "a.ts", " ", "경로 ", "notes.md", "\n", "~/", "build/", "x-", ".", "만들었어 "];
fn text(s: &mut u64, want: usize) -> String {
    let mut t = String::new();
    while t.len() < want { t.push_str(WORDS[pick(s, WORDS.len())]); }
    t
}
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let texts: Vec<String> = (0..16).map(|_| text(&mut s, 4096)).collect();
    let forms: Vec<String> = (0..16).map(|i| match i % 4 {
        0 => "src/a.ts".to_string(),
        1 => "docs/notes.md".to_string(),
        2 => "~/build/x-a.ts".to_string(),
        _ => "missing/file.rs".to_string(),
    }).collect();
    let values: Vec<String> = (0..64).map(|_| text(&mut s, 40)).collect();
    let roots: Vec<String> = (0..20).map(|i| format!("/Users/me/work/root{}", i % 15)).collect();
    let project = "/Users/me/work/root3".to_string();
    let (t, f, v, r, p) = (&texts, &forms, &values, &roots, &project);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = match cell {
        "appears" => vec![
            ("appears_hand", Box::new(move || (0..n).map(|i| hand::appears_as_path(black_box(&t[i % 16]), black_box(&f[i % 16])) as u64).sum())),
            ("appears_pruv", Box::new(move || (0..n).map(|i| sol::appears_as_path(black_box(&t[i % 16]), black_box(&f[i % 16])) as u64).sum())),
        ],
        "encode" => vec![
            ("encode_hand", Box::new(move || (0..n).map(|i| enc_hand(black_box(&v[i % 64])).len() as u64).sum())),
            ("encode_pruv", Box::new(move || (0..n).map(|i| enc_pruv(black_box(&v[i % 64])).len() as u64).sum())),
        ],
        "roots" => vec![
            ("roots_hand", Box::new(move || (0..n).map(|_| hand::reply_path_roots(black_box(r), black_box(p)).len() as u64).sum())),
            ("roots_pruv", Box::new(move || (0..n).map(|_| sol::reply_path_roots(black_box(r), black_box(p)).len() as u64).sum())),
        ],
        _ => panic!("cell"),
    };
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <n>"),
    }
}
