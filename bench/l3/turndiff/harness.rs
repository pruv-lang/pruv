#![allow(dead_code, unused_imports)]
// LMAP-FK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (diff_sent on 100,000 turns vs 100,000 known and known_ok on 1,000 entries x 1,000 calls (L); snapshot_sent on 5,000
// sessions vs 5,000 known sigs x 200 calls (M)). The compiled Pruv module and hand Rust are the SOL / HAND path slots;
// OUTIMPL adds the rs/llvm result type (`PruvOwned<i64>`). The host halves are here: turnSignature (the stub's: an
// item's `sig` cut to turn_diff_sig_length, the order sig `O` + the ids joined by `/`), the shape / typeof checks (as
// the kind tokens run.py writes), the result assembly (`dpart!`, `snap!`). Case encodings as run.py / judge.mjs.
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// An int list result: `Vec<i64>` (hand, rs/rust) or `PruvOwned<i64>` (rs/llvm).
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

/// The Pruv module's int / bool list argument: `Vec` on rs/rust, `PruvOwned` on rs/llvm (OUTIMPL's `sol_iv` / `sol_bv`).
macro_rules! iv { (hand, $v:expr) => { ($v).clone() }; (sol, $v:expr) => { sol_iv(&$v) }; }
macro_rules! bv { (hand, $v:expr) => { ($v).clone() }; (sol, $v:expr) => { sol_bv(&$v) }; }

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn join(v: &[i64]) -> String {
    if v.is_empty() { "-".to_string() } else { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }
}

struct Toks<'a> { w: Vec<&'a str>, i: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.i += 1; self.w[self.i - 1] }
    fn num(&mut self) -> usize { self.next().parse().unwrap() }
    fn text(&mut self) -> String { text(self.next()) }
}

/// A known table: absent, null, not a plain object, or its entries (value kind 0 text / 1 other, key, value).
enum Tbl { U, N, X, O(Vec<i64>, Vec<String>, Vec<String>) }
fn tbl(t: &mut Toks) -> Tbl {
    match t.next() {
        "U" => Tbl::U,
        "N" => Tbl::N,
        "X" => Tbl::X,
        "O" => {
            let n = t.num();
            let (mut k, mut ks, mut vs) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..n {
                k.push(t.num() as i64);
                ks.push(t.text());
                vs.push(t.text());
            }
            Tbl::O(k, ks, vs)
        }
        x => panic!("bad table {x}"),
    }
}
/// A record array: None when not an array, else (id is a text, id, sig) per element.
type Arr = Option<(Vec<bool>, Vec<String>, Vec<String>)>;
fn arr(t: &mut Toks) -> Arr {
    match t.next() {
        "U" => None,
        "A" => {
            let n = t.num();
            let (mut a, mut b, mut c) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..n {
                a.push(t.next() == "1");
                b.push(t.text());
                c.push(t.text());
            }
            Some((a, b, c))
        }
        x => panic!("bad array {x}"),
    }
}
enum Recs { U, X, O(Tbl, Tbl) }
fn recs(t: &mut Toks) -> Recs {
    match t.next() {
        "U" => Recs::U,
        "X" => Recs::X,
        "O" => { let d = tbl(t); let c = tbl(t); Recs::O(d, c) }
        x => panic!("bad records {x}"),
    }
}
struct Sess { ids: Vec<String>, sigs: Vec<String>, deleg: Arr, comp: Arr }
fn sess(t: &mut Toks) -> Sess {
    let n = t.num();
    let (mut ids, mut sigs) = (Vec::new(), Vec::new());
    for _ in 0..n {
        ids.push(t.text());
        sigs.push(sig_of(&t.text()));
    }
    let deleg = arr(t);
    let comp = arr(t);
    let deleg = deleg.map(|(a, b, c)| (a, b, c.iter().map(|s| sig_of(s)).collect()));
    let comp = comp.map(|(a, b, c)| (a, b, c.iter().map(|s| sig_of(s)).collect()));
    Sess { ids, sigs, deleg, comp }
}

/// turnSignature of an item with a `sig` field (the stub's digest) cut to TURN_DIFF_SIG_LENGTH UTF-16 units (the
/// generated sigs are ASCII).
fn sig_of(s: &str) -> String { s.chars().take(hand::turn_diff_sig_length() as usize).collect() }

/// The (keys, values) of a table when it is a plain object that passes known_ok, else the empty table.
macro_rules! checked {
    ($m:ident, $tb:expr, $max:expr) => {{
        match $tb {
            Tbl::O(k, ks, vs) if $m::known_ok(&iv!($m, *k), ks, vs, $max, $m::turn_diff_text_max()) => (ks.clone(), vs.clone()),
            _ => (Vec::new(), Vec::new()),
        }
    }};
}

/// One records column: `*` (input array kept) or `=` and the indexes sent.
macro_rules! column {
    ($m:ident, $tb:expr, $a:expr) => {{
        let tb: Option<&Tbl> = $tb;
        let a: &Arr = $a;
        match (tb, a) {
            (Some(Tbl::O(k, ks, vs)), Some((is, ids, sigs))) if $m::known_ok(&iv!($m, *k), ks, vs, $m::record_diff_known_max(), $m::turn_diff_text_max()) => {
                let rd = $m::record_diff(&bv!($m, *is), ids, sigs, ks, vs);
                let rd = rd.codes();
                if rd[0] == 0 { "*".to_string() } else { format!("={}", join(&rd[1..])) }
            }
            _ => "*".to_string(),
        }
    }};
}

/// The turn / record part: plan 1 the turn diff, plan 2 the turn diff then the record diff.
macro_rules! dpart {
    ($m:ident, $plan:expr, $s:expr, $known:expr, $recs:expr) => {{
        let (plan, s, known, recs): (i64, &Sess, (Vec<String>, Vec<String>), &Recs) = ($plan, $s, $known, $recs);
        let sent = $m::diff_sent(&s.ids, &s.sigs, &known.0, &known.1);
        let mut o = format!("t={}", join(sent.codes()));
        if plan == 1 {
            o.push_str("/r-");
        } else {
            let (d, c) = match recs { Recs::O(d, c) => (Some(d), Some(c)), _ => (None, None) };
            o.push_str(&format!("/d{}/c{}", column!($m, d, &s.deleg), column!($m, c, &s.comp)));
        }
        o
    }};
}

macro_rules! dcase {
    ($m:ident, $s:expr, $known:expr, $recs:expr) => {{
        let (s, known, recs): (&Option<Sess>, &Tbl, &Recs) = ($s, $known, $recs);
        let plan = $m::apply_plan(!matches!(known, Tbl::U | Tbl::N), s.is_some(), !matches!(recs, Recs::U));
        if plan == 0 { "same".to_string() } else {
            dpart!($m, plan, s.as_ref().unwrap(), checked!($m, known, $m::turn_diff_known_max()), recs)
        }
    }};
}

/// A snapshot known: sessions (kind, entry kinds, entries), order (kind, text), fields (kind, kinds, sigs), turns, records.
struct SKnown {
    sessions_kind: i64, session_kinds: Vec<i64>, sessions: Vec<String>, order_kind: i64, order: String,
    fields_kind: i64, field_kinds: Vec<i64>, fields: Vec<String>, turns: Tbl, recs: Recs,
}
fn sig_kind(t: &mut Toks) -> (i64, String) { let k = t.num() as i64; (k, t.text()) }

macro_rules! scase {
    ($m:ident, $items:expr, $present:expr, $fsigs:expr, $s:expr, $known:expr) => {{
        let (items, present, fsigs, s, known): (&Option<(Vec<String>, Vec<String>)>, &Vec<bool>, &Vec<String>, &Option<Sess>, &Option<SKnown>) =
            ($items, $present, $fsigs, $s, $known);
        match items {
            None => "same".to_string(),
            Some((ids, sigs)) => {
                let ok = match known {
                    Some(k) => $m::snapshot_known_ok(k.sessions_kind, &iv!($m, k.session_kinds), &k.sessions, k.order_kind, &k.order,
                                                     k.fields_kind, &iv!($m, k.field_kinds), &k.fields),
                    None => false,
                };
                let k = known.as_ref().filter(|_| ok);
                let empty: Vec<String> = Vec::new();
                let have = match k { Some(k) if k.sessions_kind == 1 => &k.sessions, _ => &empty };
                let sent = $m::snapshot_sent(sigs, have);
                let kp: Vec<bool> = (0..3).map(|i| matches!(k, Some(k) if k.fields_kind == 1 && k.field_kinds[i] == 1)).collect();
                let kf: Vec<String> = (0..3).map(|i| match k { Some(k) if k.fields_kind == 1 => k.fields[i].clone(), _ => String::new() }).collect();
                let om = $m::fields_omitted(&bv!($m, *present), fsigs, &bv!($m, kp), &kf);
                let osig: String = format!("O{}", ids.join("/")).chars().take($m::turn_diff_sig_length() as usize).collect();
                let so = match k {
                    Some(k) => $m::order_sent(k.order_kind == 1, &k.order, &osig),
                    None => $m::order_sent(false, "", &osig),
                };
                let mut o = format!("s={}/om={}/so={}/", join(sent.codes()), join(om.codes()), so as i64);
                let turns_given = matches!(k, Some(k) if !matches!(k.turns, Tbl::U));
                let records_given = matches!(k, Some(k) if !matches!(k.recs, Recs::U));
                let plan = $m::apply_plan(turns_given, s.is_some(), records_given);
                if plan == 0 {
                    o.push_str("t-");
                } else {
                    let k = k.unwrap();
                    o.push_str(&dpart!($m, plan, s.as_ref().unwrap(), checked!($m, &k.turns, $m::turn_diff_known_max()), &k.recs));
                }
                o
            }
        }
    }};
}

fn case(line: &str) -> String {
    let mut t = Toks { w: line.split(' ').collect(), i: 2 };
    let out = match t.w[0] {
        "K" => {
            // the judge prints the field names; the piece gives their count (the 3 names in host order)
            let k = |a: [i64; 7]| format!("{};{};{};{};{};{};{}", a[0], a[1], a[2], a[3],
                                           if a[4] == 3 { "engines,engine,worktrees".to_string() } else { format!("{} fields", a[4]) }, a[5], a[6]);
            let h = k([hand::turn_diff_known_max(), hand::turn_diff_text_max(), hand::turn_diff_sig_length(), hand::record_diff_known_max(),
                       hand::snapshot_diff_field_count(), hand::snapshot_known_sessions_max(), hand::snapshot_known_text_max()]);
            let s = k([sol::turn_diff_known_max(), sol::turn_diff_text_max(), sol::turn_diff_sig_length(), sol::record_diff_known_max(),
                       sol::snapshot_diff_field_count(), sol::snapshot_known_sessions_max(), sol::snapshot_known_text_max()]);
            return format!("{h}\t{s}");
        }
        "D" => {
            let s = if t.next() == "1" { Some(sess(&mut t)) } else { None };
            let known = tbl(&mut t);
            let r = recs(&mut t);
            format!("{}\t{}", dcase!(hand, &s, &known, &r), dcase!(sol, &s, &known, &r))
        }
        "S" => {
            let items = match t.next() {
                "A" => {
                    let n = t.num();
                    let (mut ids, mut sigs) = (Vec::new(), Vec::new());
                    for _ in 0..n { ids.push(t.text()); sigs.push(sig_of(&t.text())); }
                    Some((ids, sigs))
                }
                _ => None,
            };
            let (mut present, mut fsigs) = (Vec::new(), Vec::new());
            for _ in 0..3 {
                let (k, s) = sig_kind(&mut t);
                present.push(k == 1);
                fsigs.push(sig_of(&s));
            }
            let s = if t.next() == "1" { Some(sess(&mut t)) } else { None };
            let known = if t.next() == "O" {
                let (sessions_kind, mut session_kinds, mut sessions) = (t.num() as i64, Vec::new(), Vec::new());
                if sessions_kind == 1 {
                    for _ in 0..t.num() { session_kinds.push(t.num() as i64); sessions.push(t.text()); }
                }
                let (order_kind, order) = sig_kind(&mut t);
                let fields_kind = t.num() as i64;
                let (mut field_kinds, mut fields) = (Vec::new(), Vec::new());
                if fields_kind == 1 {
                    for _ in 0..3 { let (k, s) = sig_kind(&mut t); field_kinds.push(k); fields.push(s); }
                }
                let turns = tbl(&mut t);
                let recs = recs(&mut t);
                Some(SKnown { sessions_kind, session_kinds, sessions, order_kind, order, fields_kind, field_kinds, fields, turns, recs })
            } else { None };
            format!("{}\t{}", scase!(hand, &items, &present, &fsigs, &s, &known), scase!(sol, &items, &present, &fsigs, &s, &known))
        }
        _ => panic!("bad case {line}"),
    };
    assert_eq!(t.i, t.w.len(), "unread tokens in {line}");
    out
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn sig(s: &mut u64) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    (0..22).map(|_| A[(xs(s) % 64) as usize] as char).collect()
}

fn leak<T>(v: Vec<T>) -> &'static [T] { Box::leak(v.into_boxed_slice()) }

fn perf(rounds: usize, cell: &str) {
    let mut s = 0x9E3779B97F4A7C15u64;
    type F = Box<dyn Fn() -> u64>;
    let lanes: Vec<(&str, F)> = if cell == "M" {
        // snapshot_sent: 5,000 session sigs vs 5,000 known sigs (half shared), 200 calls (M)
        let sigs: Vec<String> = (0..5000).map(|_| sig(&mut s)).collect();
        let have: Vec<String> = (0..5000).map(|i| if i % 2 == 0 { sigs[(i * 7) % 5000].clone() } else { sig(&mut s) }).collect();
        let (sigs, have): (&'static Vec<String>, &'static Vec<String>) = (Box::leak(Box::new(sigs)), Box::leak(Box::new(have)));
        let snap = |pruv: bool| -> F {
            Box::new(move || (0..200usize).map(|_| {
                let (a, b) = black_box((sigs, have));
                (if pruv { sol::snapshot_sent(a, b).codes().len() } else { hand::snapshot_sent(a, b).len() }) as u64
            }).sum())
        };
        vec![("snap_hand", snap(false)), ("snap_pruv", snap(true))]
    } else {
        // diff_sent: 100,000 turns vs 100,000 known (half same sig, a quarter another sig, a quarter other ids), 1 call (L)
        let ids: Vec<String> = (0..100_000).map(|i| format!("turn-{i}")).collect();
        let sigs: Vec<String> = (0..100_000).map(|_| sig(&mut s)).collect();
        let kk: Vec<String> = (0..100_000).map(|i| if i % 4 == 3 { format!("gone-{i}") } else { ids[i].clone() }).collect();
        let kv: Vec<String> = (0..100_000).map(|i| if i % 4 == 2 { sig(&mut s) } else { sigs[i].clone() }).collect();
        let d: &'static (Vec<String>, Vec<String>, Vec<String>, Vec<String>) = Box::leak(Box::new((ids, sigs, kk, kv)));
        // known_ok: 16 tables of 1,000 entries (keys up to 40 units, some Korean, values 22), 1,000 calls (L)
        let tables: &'static [(Vec<i64>, Vec<String>, Vec<String>)] = leak((0..16).map(|_| {
            let keys: Vec<String> = (0..1000).map(|i| if i % 10 == 0 { format!("장면-{}", "가".repeat(30)) } else { format!("turn-{}-{}", i, xs(&mut s) % 100_000) }).collect();
            let vals: Vec<String> = (0..1000).map(|_| sig(&mut s)).collect();
            (vec![0; 1000], keys, vals)
        }).collect());
        let diff = |pruv: bool| -> F {
            Box::new(move || {
                let (a, b, c, e) = black_box((&d.0, &d.1, &d.2, &d.3));
                (if pruv { sol::diff_sent(a, b, c, e).codes().len() } else { hand::diff_sent(a, b, c, e).len() }) as u64
            })
        };
        let kinds = leak(tables.iter().map(|t| sol_iv(&t.0)).collect());
        let kok = |pruv: bool| -> F {
            Box::new(move || (0..1000usize).map(|r| {
                let (k, ks, vs) = black_box(&tables[r % tables.len()]);
                (if pruv { sol::known_ok(&kinds[r % kinds.len()], ks, vs, 1000, 128) } else { hand::known_ok(k, ks, vs, 1000, 128) }) as u64
            }).sum())
        };
        vec![("diff_hand", diff(false)), ("diff_pruv", diff(true)), ("knownok_hand", kok(false)), ("knownok_pruv", kok(true))]
    };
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
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
