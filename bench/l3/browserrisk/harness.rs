#![allow(dead_code, unused_imports)]
// LMAP-AK harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is the SOL path, the hand Rust the HAND path. The OUTIMPL slot below adds the rs/llvm types:
// results (`PruvOwned<i64>`, `PruvOwned<u8>`) and `SolInts`, the `Vec<i64>` input form of `grants_cover` (`Vec<i64>` on
// rs/rust, `PruvOwned<i64>` on rs/llvm), built once per case / before the timed loop.
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`); f64 values are `f` + 16 hex digits of the bits.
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

/// A risk code list: `Vec<i64>` (hand, rs/rust) or `PruvOwned<i64>` (rs/llvm).
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn sol_grants(origin: &str, risks: &SolInts, has: bool, grants: &Vec<String>, modes: &SolInts) -> bool { sol::grants_cover(origin, risks, has, grants, modes) }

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
fn codes<C: Codes>(c: &C) -> String {
    let v = c.codes();
    if v.is_empty() { "-".to_string() } else { v.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",") }
}
fn ints(w: &str) -> Vec<i64> { if w == "-" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn num(w: &str) -> f64 { f64::from_bits(u64::from_str_radix(&w[1..], 16).unwrap()) }
fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }

/// The 15 facts words after the tag: has empty tag role name inForm isSubmit isButton textual method formOrigin
/// inDialog context isSearch frameOrigin (booleans 0/1, strings hex words).
struct F { has: bool, empty: bool, tag: String, role: String, name: String, in_form: bool, is_submit: bool, is_button: bool,
           textual: bool, method: String, form_origin: String, in_dialog: bool, context: String, is_search: bool, frame_origin: String }
fn facts(w: &[&str]) -> F {
    let b = |i: usize| w[i] == "1";
    F { has: b(0), empty: b(1), tag: unhex(w[2]), role: unhex(w[3]), name: unhex(w[4]), in_form: b(5), is_submit: b(6),
        is_button: b(7), textual: b(8), method: unhex(w[9]), form_origin: unhex(w[10]), in_dialog: b(11), context: unhex(w[12]),
        is_search: b(13), frame_origin: unhex(w[14]) }
}
macro_rules! judge {
    ($m:ident, $f:ident, $fun:ident, $last:expr) => {
        $m::$fun($f.has, $f.empty, &$f.tag, &$f.role, &$f.name, $f.in_form, $f.is_submit, $f.is_button, $f.textual, &$f.method,
                &$f.form_origin, $f.in_dialog, &$f.context, $f.is_search, &$f.frame_origin, $last)
    };
}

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
    match w[0] {
        "C" => { let t = unhex(w[1]); format!("{}|{}", codes(&hand::classify_words(&t)), codes(&sol::classify_words(&t))) }
        "F" => {
            let f = facts(&w[1..16]);
            let i = w[16] == "1";
            format!("{}|{}", codes(&judge!(hand, f, judge_facts, i)), codes(&judge!(sol, f, judge_facts, i)))
        }
        "U" => {
            let f = facts(&w[1..16]);
            let b = w[16] == "1";
            format!("{}|{}", codes(&judge!(hand, f, judge_upload, b)), codes(&judge!(sol, f, judge_upload, b)))
        }
        "P" => {
            let f = facts(&w[1..16]);
            let k: i64 = w[16].parse().unwrap();
            format!("{}|{}", codes(&judge!(hand, f, judge_press, k)), codes(&judge!(sol, f, judge_press, k)))
        }
        "D" => {
            let (ty, m) = (unhex(w[1]), unhex(w[2]));
            format!("{}|{}", codes(&hand::judge_dialog(&ty, &m)), codes(&sol::judge_dialog(&ty, &m)))
        }
        "G" => {
            let origin = unhex(w[1]);
            let has = w[2] == "1";
            let risks = ints(w[3]);
            let modes = ints(w[4]);
            let grants: Vec<String> = w[5..].iter().map(|x| unhex(x)).collect();
            let h = hand::grants_cover(&origin, &risks, has, &grants, &modes);
            let b = |x: bool| if x { "1" } else { "0" };
            format!("{}|{}", b(h), b(sol_grants(&origin, &sol_ints(&risks), has, &grants, &sol_ints(&modes))))
        }
        "S" => {
            let secret = w[1] == "1";
            let t = unhex(w[2]);
            let h = hand::summarize_text(&t, secret).map_or("none".to_string(), |s| hex(s.as_bytes()));
            let p = sol::summarize_text(&t, secret).map_or("none".to_string(), |s| hex(s.as_bytes()));
            format!("{h}|{p}")
        }
        "R" => {
            let (hr, x, y, rw, rh, hv, vw, vh) = (w[1] == "1", num(w[2]), num(w[3]), num(w[4]), num(w[5]), w[6] == "1", num(w[7]), num(w[8]));
            let h = if hand::rect_ratio_flag(hr, x, y, rw, rh, hv, vw, vh) {
                [hand::rect_ratio_x(hr, x, y, rw, rh, hv, vw, vh), hand::rect_ratio_y(hr, x, y, rw, rh, hv, vw, vh),
                 hand::rect_ratio_width(hr, x, y, rw, rh, hv, vw, vh), hand::rect_ratio_height(hr, x, y, rw, rh, hv, vw, vh)]
                    .map(bits).join(" ")
            } else { "none".to_string() };
            let p = if sol::rect_ratio_flag(hr, x, y, rw, rh, hv, vw, vh) {
                [sol::rect_ratio_x(hr, x, y, rw, rh, hv, vw, vh), sol::rect_ratio_y(hr, x, y, rw, rh, hv, vw, vh),
                 sol::rect_ratio_width(hr, x, y, rw, rh, hv, vw, vh), sol::rect_ratio_height(hr, x, y, rw, rh, hv, vw, vh)]
                    .map(bits).join(" ")
            } else { "none".to_string() };
            format!("{h}|{p}")
        }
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

fn perf(rounds: usize, n: usize) {
    let names = texts(n, 0x9E3779B97F4A7C15);
    let ctx = texts(n, 0xD1B54A32D192ED03);
    let origin = "https://shop.example".to_string();
    let grants: Vec<String> = ["delete", "send", "submit", "upload"].iter().map(|k| format!("{origin}|{k}")).collect();
    let modes: Vec<i64> = vec![-1, -1, -1, -1, -1, -1, -1, -1];
    let risks: Vec<Vec<i64>> = (0..n).map(|i| vec![1 + (i as i64 % 2), 4, 7]).collect();
    let (prisks, pmodes): (Vec<SolInts>, SolInts) = (risks.iter().map(|r| sol_ints(r)).collect(), sol_ints(&modes));
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("facts_hand", Box::new(|| names.iter().zip(ctx.iter()).map(|(a, b)| hand::judge_facts(true, false, "button", "button", black_box(a), true, true, true, false, "post", "", false, black_box(b), false, "", false).len() as u64).sum())),
        ("facts_pruv", Box::new(|| names.iter().zip(ctx.iter()).map(|(a, b)| sol::judge_facts(true, false, "button", "button", black_box(a), true, true, true, false, "post", "", false, black_box(b), false, "", false).codes().len() as u64).sum())),
        ("summary_hand", Box::new(|| ctx.iter().map(|t| hand::summarize_text(black_box(t), false).map_or(0, |s| s.len()) as u64).sum())),
        ("summary_pruv", Box::new(|| ctx.iter().map(|t| sol::summarize_text(black_box(t), false).map_or(0, |s| s.len()) as u64).sum())),
        ("signature_hand", Box::new(|| ctx.iter().map(|t| hand::dialog_signature("confirm", black_box(t)).text().len() as u64).sum())),
        ("signature_pruv", Box::new(|| ctx.iter().map(|t| sol::dialog_signature("confirm", black_box(t)).text().len() as u64).sum())),
        ("grants_hand", Box::new(|| risks.iter().map(|r| hand::grants_cover(&origin, black_box(r), true, &grants, &modes) as u64).sum())),
        ("grants_pruv", Box::new(|| prisks.iter().map(|r| sol_grants(&origin, black_box(r), true, &grants, &pmodes) as u64).sum())),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
