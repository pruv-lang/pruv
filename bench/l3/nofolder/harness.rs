#![allow(dead_code, unused_imports)]
// LMAP-BU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result types.
// Encodings as judge.mjs: text hex (`-` = empty in case lines, '' in results), text list `L` + hex items, bool 0 / 1.
// In case lines a text list is `-` or `k<hex>` items joined by `,`. The host parts (join / resolved / the Maps / the
// loops of rebaseNoFolder and removeNoFolder) are written here with the judge's stub formulas, once for both lanes.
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

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn l_of(v: &[String]) -> String { "L".to_string() + &v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn b(x: bool) -> String { (x as u8).to_string() }
fn st(t: &[u8]) -> String { String::from_utf8(t.to_vec()).unwrap() }

const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

// One lane's entries, so the host code below runs the same for hand and Pruv.
struct Lane {
    chats: fn() -> String,
    legacy: fn() -> String,
    folder_name: fn(&str) -> bool,
    name_as_is: fn(&str) -> bool,
    chat_key: fn(&str, &str) -> String,
    root_kind: fn(&str) -> i64,
    root_dir: fn(&str) -> String,
    root_has_name: fn(&str) -> bool,
    root_name: fn(&str) -> String,
    own_name: fn(i64) -> String,
    canonical_choice: fn(&str, bool) -> i64,
    rebase_mode: fn(bool, &str, &str) -> i64,
    rebase_value: fn(&str, &str, &str, bool, &str) -> String,
    key_has_name: fn(&str, &str) -> bool,
    keeps_folder_place: fn(bool) -> bool,
}

const HAND: Lane = Lane {
    chats: || hand::no_folder_chats_dir().to_string(),
    legacy: || hand::no_folder_legacy_dir().to_string(),
    folder_name: |t| hand::folder_name(t),
    name_as_is: |t| hand::name_as_is(t),
    chat_key: |r, n| hand::chat_key(r, n),
    root_kind: |p| hand::root_kind(p),
    root_dir: |p| hand::root_dir(p),
    root_has_name: |p| hand::root_has_name(p),
    root_name: |p| hand::root_name(p),
    own_name: |k| hand::own_name(k).to_string(),
    canonical_choice: |p, c| hand::canonical_choice(p, c),
    rebase_mode: |n, p, c| hand::rebase_mode(n, p, c),
    rebase_value: |v, o, c, h, l| hand::rebase_value(v, o, c, h, l),
    key_has_name: |k, n| hand::key_has_name(k, n),
    keeps_folder_place: |n| hand::keeps_folder_place(n),
};

const PRUV: Lane = Lane {
    chats: || st(sol::no_folder_chats_dir().text()),
    legacy: || st(sol::no_folder_legacy_dir().text()),
    folder_name: |t| sol::folder_name(t),
    name_as_is: |t| sol::name_as_is(t),
    chat_key: |r, n| st(sol::chat_key(r, n).text()),
    root_kind: |p| sol::root_kind(p),
    root_dir: |p| st(sol::root_dir(p).text()),
    root_has_name: |p| sol::root_has_name(p),
    root_name: |p| st(sol::root_name(p).text()),
    own_name: |k| st(sol::own_name(k).text()),
    canonical_choice: |p, c| sol::canonical_choice(p, c),
    rebase_mode: |n, p, c| sol::rebase_mode(n, p, c),
    rebase_value: |v, o, c, h, l| st(sol::rebase_value(v, o, c, h, l).text()),
    key_has_name: |k, n| sol::key_has_name(k, n),
    keeps_folder_place: |n| sol::keeps_folder_place(n),
};

// C | F text | N id | K root name | R path | O path | Z path root has cached | B nf pp current lh legacy rels dels
// | X id has root keys | W nf
fn case(m: &Lane, line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "C" => format!("{}|{}", hx((m.chats)().as_bytes()), hx((m.legacy)().as_bytes())),
        "F" => b((m.folder_name)(&unhex(w[1]))),
        "N" => b((m.name_as_is)(&unhex(w[1]))),
        "K" => hx((m.chat_key)(&unhex(w[1]), &unhex(w[2])).as_bytes()),
        "R" => {
            let p = unhex(w[1]);
            format!("{}|{}|{}|{}", (m.root_kind)(&p), hx((m.root_dir)(&p).as_bytes()), b((m.root_has_name)(&p)),
                    hx((m.root_name)(&p).as_bytes()))
        }
        "O" => {
            let k = (m.root_kind)(&unhex(w[1]));
            if k == 0 { "0|-".to_string() } else { format!("0|{}", hx((m.own_name)(k).as_bytes())) }
        }
        "Z" => {
            let (p, root, cached) = (unhex(w[1]), unhex(w[2]), unhex(w[4]));
            let out = match (m.canonical_choice)(&p, w[3] == "1") {
                0 => root,
                1 => cached,
                2 => format!("J({},{})", root, (m.root_name)(&p)),
                _ => format!("R(J(D,{}))", (m.legacy)()),
            };
            hx(out.as_bytes())
        }
        "B" => {
            let (nf, mut pp, cur, lh, legacy) = (w[1] == "1", unhex(w[2]), unhex(w[3]), w[4] == "1", unhex(w[5]));
            let (mut rels, mut dels) = (names(w[6]), names(w[7]));
            let mode = (m.rebase_mode)(nf, &pp, &cur);
            if mode == 1 {
                for d in dels.iter_mut() { *d = (m.rebase_value)(d, &pp, &cur, lh, &legacy); }
            } else if mode == 2 {
                let old = std::mem::replace(&mut pp, cur.clone());
                for r in rels.iter_mut() { *r = (m.rebase_value)(r, &old, &cur, false, ""); }
                for d in dels.iter_mut() { *d = (m.rebase_value)(d, &old, &cur, lh, &legacy); }
            }
            let rels: Vec<String> = rels.chunks(2).filter(|c| c.len() == 2).flatten().cloned().collect();
            format!("{}|{}|{}", hx(pp.as_bytes()), l_of(&rels), l_of(&dels))
        }
        "X" => {
            let id = unhex(w[1]);
            let root = if w[2] == "1" { unhex(w[3]) } else { format!("D/{}", (m.chats)()) };
            let keys = names(w[4]);
            let name = if (m.name_as_is)(&id) { id } else { HEX[..32].to_string() };
            if !(m.folder_name)(&name) {
                return format!("{}|L", l_of(&keys));
            }
            let left: Vec<String> = keys.into_iter().filter(|k| !(m.key_has_name)(k, &name)).collect();
            format!("{}|{}", l_of(&left), l_of(&[format!("{}/{}", root, name)]))
        }
        "W" => {
            let nf = w[1] == "1";
            if (m.keeps_folder_place)(nf) { "1|isolation,place,text".to_string() } else { "0|text".to_string() }
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// paths as the app sees them: chat folders under the root (posix and Windows separators, mixed case), the root, the
// legacy folder, project folders that are none of these
fn perf_paths(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let id = format!("{:016x}{:016x}", r, r.rotate_left(17));
        match r % 6 {
            0 | 1 => format!("/Users/someone/Library/Application Support/Lair/no-folder-chats/{id}"),
            2 => format!("C:\\Users\\someone\\AppData\\Roaming\\Lair\\No-Folder-Chats\\{id}\\"),
            3 => "/Users/someone/Library/Application Support/Lair/no-folder-cwd".to_string(),
            4 => "/Users/someone/Library/Application Support/Lair/no-folder-chats".to_string(),
            _ => format!("/Users/someone/Projects/app-{}/src/components", r % 97),
        }
    }).collect()
}

// session ids: uuid-like ids (kept as is), ids with characters outside the shape, the two reserved names in any case
fn perf_ids(n: usize) -> Vec<String> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    (0..n).map(|_| {
        let r = xs(&mut s);
        match r % 8 {
            0 => "No-Folder-Chats".to_string(),
            1 => "no-folder-cwd".to_string(),
            2 => format!("{:08x}.{:04x}", r as u32, r >> 48),
            _ => format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", r as u32, (r >> 32) & 0xffff, (r >> 48) & 0xffff,
                         r & 0xfff, r >> 16),
        }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let big = cell == "L";
    // M is one path / one id; one call is below the timer's resolution, so the M cell is timed as 1,000 back-to-back
    // calls over that one input and reported per round of 1,000 (README "Perf")
    let (paths, ids, reps) = if big { (perf_paths(10_000), perf_ids(10_000), 1) } else { (perf_paths(1), perf_ids(1), 1000) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("root_hand", Box::new(|| (0..reps).map(|_| paths.iter().map(|p| hand::root_kind(black_box(p)) as u64
            + hand::root_has_name(black_box(p)) as u64).sum::<u64>()).sum())),
        ("root_pruv", Box::new(|| (0..reps).map(|_| paths.iter().map(|p| sol::root_kind(black_box(p)) as u64
            + sol::root_has_name(black_box(p)) as u64).sum::<u64>()).sum())),
        ("name_hand", Box::new(|| (0..reps).map(|_| ids.iter().filter(|i| hand::name_as_is(black_box(i))).count() as u64).sum())),
        ("name_pruv", Box::new(|| (0..reps).map(|_| ids.iter().filter(|i| sol::name_as_is(black_box(i))).count() as u64).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case(&HAND, line), case(&PRUV, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
