#![allow(dead_code, unused_imports)]
// LMAP-AK harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// OUTIMPL adds the PruvText adapter on rs/llvm (`dialog_signature` returns PruvText there).
// The facts and grants inputs are built once per case or before the timed loop.
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`); f64 values are `f` + 16 hex digits of the bits.
// A risk kind prints as its place in BROWSER_ACTION_RISKS, as judge.mjs prints it.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvText` (rs/llvm).
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn unhex(w: &str) -> String {
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String {
    if b.is_empty() { return "-".to_string(); }
    let mut o = String::new();
    for x in b { o.push_str(&format!("{x:02x}")); }
    o
}
fn num(w: &str) -> f64 { f64::from_bits(u64::from_str_radix(&w[1..], 16).unwrap()) }
fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }

/// One copy of the type glue per side: `hand` and `sol` have the same type names.
macro_rules! side {
    ($name:ident, $m:ident) => {
        mod $name {
            use crate::$m::{Mode, PressKey, Rect, Risk, RiskFacts, RiskModes, View};
            const KINDS: [Risk; 8] = [Risk::Payment, Risk::Delete, Risk::Send, Risk::Account, Risk::Submit, Risk::Unknown,
                                      Risk::Credential, Risk::Upload];
            pub fn codes(v: &[Risk]) -> String {
                if v.is_empty() { return "-".to_string(); }
                v.iter().map(|k| KINDS.iter().position(|x| x == k).unwrap().to_string()).collect::<Vec<_>>().join(",")
            }
            pub fn risks(w: &str) -> Vec<Risk> {
                if w == "-" { Vec::new() } else { w.split(',').map(|x| KINDS[x.parse::<usize>().unwrap()]).collect() }
            }
            /// `u` is undefined; else 8 values -1 (unset), 0 ask, 1 site, 2 allow.
            pub fn modes(w: &str) -> Option<RiskModes> {
                if w == "u" { return None; }
                let v: Vec<Option<Mode>> = w.split(',').map(|x| match x { "0" => Some(Mode::Ask), "1" => Some(Mode::Site), "2" => Some(Mode::Allow), _ => None }).collect();
                Some(RiskModes { payment: v[0], delete: v[1], send: v[2], account: v[3], submit: v[4], unknown: v[5], credential: v[6], upload: v[7] })
            }
            pub fn key(w: &str) -> PressKey { if w == "0" { PressKey::Enter } else { PressKey::Space } }
            pub fn blank() -> RiskFacts {
                RiskFacts { empty: false, tag: String::new(), role: String::new(), name: String::new(), in_form: false, is_submit: false,
                    is_button: false, textual: false, method: String::new(), form_origin: String::new(), in_dialog: false,
                    context: String::new(), is_search: false, frame_origin: String::new(), rect: None, view: None }
            }
            /// The 15 facts words after the tag: has empty tag role name inForm isSubmit isButton textual method formOrigin
            /// inDialog context isSearch frameOrigin (booleans 0/1, strings hex words).
            pub fn facts(w: &[&str]) -> Option<RiskFacts> {
                let b = |i: usize| w[i] == "1";
                let s = |i: usize| crate::unhex(w[i]);
                if !b(0) { return None; }
                Some(RiskFacts { empty: b(1), tag: s(2), role: s(3), name: s(4), in_form: b(5), is_submit: b(6), is_button: b(7),
                    textual: b(8), method: s(9), form_origin: s(10), in_dialog: b(11), context: s(12), is_search: b(13),
                    frame_origin: s(14), rect: None, view: None })
            }
            pub fn rect_facts(w: &[&str]) -> RiskFacts {
                let n = |i: usize| crate::num(w[i]);
                let rect = if w[1] == "1" { Some(Rect { x: n(2), y: n(3), w: n(4), h: n(5) }) } else { None };
                let view = if w[6] == "1" { Some(View { w: n(7), h: n(8) }) } else { None };
                RiskFacts { rect, view, ..blank() }
            }
            pub fn ratio(f: &RiskFacts) -> String {
                crate::$m::rect_ratio(f).map_or("none".to_string(), |r| [r.x, r.y, r.width, r.height].map(crate::bits).join(" "))
            }
        }
    };
}
side!(hs, hand);
side!(ps, sol);

// C text                       classifyWords(text)
// F facts(15) implicit         judgeFacts(has ? facts : null, { implicit })
// U facts(15) button           judgeUpload(has ? facts : null, button)
// P facts(15) kind             judgePress(has ? facts : null, kind 0 enter / 1 space)
// D ty message                 judgeDialog(type, message)
// G origin has risks modes grants...   grantsCover(origin, risks, has ? grants : undefined, modes)
// S secret text                summarizeText(text, secret)
// R hasRect x y w h hasView vw vh      rectRatio(facts)
// X ty message                 dialogSignature(type, message)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let b01 = |x: bool| if x { "1" } else { "0" };
    match w[0] {
        "C" => { let t = unhex(w[1]); format!("{}|{}", hs::codes(&hand::classify_words(&t)), ps::codes(&sol::classify_words(&t))) }
        "F" => {
            let i = w[16] == "1";
            format!("{}|{}", hs::codes(&hand::judge_facts(&hs::facts(&w[1..16]), i)), ps::codes(&sol::judge_facts(&ps::facts(&w[1..16]), i)))
        }
        "U" => {
            let b = w[16] == "1";
            format!("{}|{}", hs::codes(&hand::judge_upload(&hs::facts(&w[1..16]), b)), ps::codes(&sol::judge_upload(&ps::facts(&w[1..16]), b)))
        }
        "P" => format!("{}|{}", hs::codes(&hand::judge_press(&hs::facts(&w[1..16]), hs::key(w[16]))),
                       ps::codes(&sol::judge_press(&ps::facts(&w[1..16]), ps::key(w[16])))),
        "D" => {
            let (ty, m) = (unhex(w[1]), unhex(w[2]));
            format!("{}|{}", hs::codes(&hand::judge_dialog(&ty, &m)), ps::codes(&sol::judge_dialog(&ty, &m)))
        }
        "G" => {
            let origin = unhex(w[1]);
            let grants: Option<Vec<String>> = if w[2] == "1" { Some(w[5..].iter().map(|x| unhex(x)).collect()) } else { None };
            let h = hand::grants_cover(&origin, &hs::risks(w[3]), &grants, hs::modes(w[4]));
            let p = sol::grants_cover(&origin, &ps::risks(w[3]), &grants, ps::modes(w[4]));
            format!("{}|{}", b01(h), b01(p))
        }
        "S" => {
            let secret = w[1] == "1";
            let t = unhex(w[2]);
            let h = hand::summarize_text(&t, secret).map_or("none".to_string(), |s| hex(s.as_bytes()));
            let p = sol::summarize_text(&t, secret).map_or("none".to_string(), |s| hex(s.as_bytes()));
            format!("{h}|{p}")
        }
        "R" => format!("{}|{}", hs::ratio(&hs::rect_facts(&w)), ps::ratio(&ps::rect_facts(&w))),
        "X" => {
            let (ty, m) = (unhex(w[1]), unhex(w[2]));
            format!("{}|{}", hex(hand::dialog_signature(&ty, &m).text()), hex(sol::dialog_signature(&ty, &m).text()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const TOKENS: [&str; 16] = ["Continue", "button", " ", " ", "\n", "결제", "삭제하기", "Pay now", "send", "unsubscribe", "Log out",
                             "é", "🦀", "account", "form", "\t\t"];

/// n element texts (names / contexts / dialog messages) of 1..=40 tokens.
fn texts(n: usize, seed: u64) -> Vec<String> {
    let mut s: u64 = seed;
    (0..n).map(|_| {
        let k = 1 + (xs(&mut s) % 40) as usize;
        (0..k).map(|_| TOKENS[(xs(&mut s) % TOKENS.len() as u64) as usize]).collect::<String>()
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Data { ctx: Vec<String>, hfacts: Vec<Option<hand::RiskFacts>>, pfacts: Vec<Option<sol::RiskFacts>>, origin: String,
              grants: Option<Vec<String>>, hrisks: Vec<Vec<hand::Risk>>, prisks: Vec<Vec<sol::Risk>> }

fn data(n: usize) -> Data {
    let names = texts(n, 0x9E3779B97F4A7C15);
    let ctx = texts(n, 0xD1B54A32D192ED03);
    let origin = "https://shop.example".to_string();
    let grants = Some(["delete", "send", "submit", "upload"].iter().map(|k| format!("{origin}|{k}")).collect::<Vec<String>>());
    let s = |x: &str| x.to_string();
    let hfacts = names.iter().zip(ctx.iter()).map(|(a, b)| Some(hand::RiskFacts { tag: s("button"), role: s("button"), name: a.clone(),
        in_form: true, is_submit: true, is_button: true, method: s("post"), context: b.clone(), ..hs::blank() })).collect();
    let pfacts = names.iter().zip(ctx.iter()).map(|(a, b)| Some(sol::RiskFacts { tag: s("button"), role: s("button"), name: a.clone(),
        in_form: true, is_submit: true, is_button: true, method: s("post"), context: b.clone(), ..ps::blank() })).collect();
    // delete or send, submit, upload
    let words: Vec<String> = (0..n).map(|i| format!("{},4,7", 1 + i % 2)).collect();
    let hrisks = words.iter().map(|w| hs::risks(w)).collect();
    let prisks = words.iter().map(|w| ps::risks(w)).collect();
    Data { ctx, hfacts, pfacts, origin, grants, hrisks, prisks }
}

fn lanes(d: &Data) -> Vec<(&'static str, Box<dyn Fn() -> u64 + '_>)> {
    let Data { ctx, hfacts, pfacts, origin, grants, hrisks, prisks } = d;
    let hm = hs::modes("-1,-1,-1,-1,-1,-1,-1,-1");
    let pm = ps::modes("-1,-1,-1,-1,-1,-1,-1,-1");
    vec![
        ("facts_hand", Box::new(move || hfacts.iter().map(|f| hand::judge_facts(black_box(f), false).len() as u64).sum())),
        ("facts_pruv", Box::new(move || pfacts.iter().map(|f| sol::judge_facts(black_box(f), false).len() as u64).sum())),
        ("summary_hand", Box::new(move || ctx.iter().map(|t| hand::summarize_text(black_box(t), false).map_or(0, |s| s.len()) as u64).sum())),
        ("summary_pruv", Box::new(move || ctx.iter().map(|t| sol::summarize_text(black_box(t), false).map_or(0, |s| s.len()) as u64).sum())),
        ("signature_hand", Box::new(move || ctx.iter().map(|t| hand::dialog_signature("confirm", black_box(t)).text().len() as u64).sum())),
        ("signature_pruv", Box::new(move || ctx.iter().map(|t| sol::dialog_signature("confirm", black_box(t)).text().len() as u64).sum())),
        ("grants_hand", Box::new(move || hrisks.iter().map(|r| hand::grants_cover(origin, black_box(r), grants, hm) as u64).sum())),
        ("grants_pruv", Box::new(move || prisks.iter().map(|r| sol::grants_cover(origin, black_box(r), grants, pm) as u64).sum())),
    ]
}

fn perf(rounds: usize, n: usize) {
    let d = data(n);
    for (name, f) in lanes(&d).iter() {
        black_box(f());
        let mut times = Vec::new();
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"check\":{sum}}}");
    }
}

fn mem(n: usize, lane: &str) {
    let d = data(n);
    let lanes = lanes(&d);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
