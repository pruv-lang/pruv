#![allow(dead_code, unused_imports)]
// LMAP-EZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Lists are `_` (empty) or comma-joined, texts `x` + UTF-8
// hex. A server is one word of `/`-joined fields (README.md "Entries"):
//   label/slug/http/target/args/keys/policy/cw/proj/scope/env/head   (list fields `.`-joined, `_` empty)
// keys are the engine keys whose value is exactly true (the host's read); the mask is built here with the lane's
// engine_index. For a manifest server in X, scope is its projectName ('' absent) and proj is found by scope_project.
//   C title computer en                    -> copy_title
//   T label computer en taken              -> copy_server_label
//   H args                                 -> has_secret_arg
//   M command win pathext path exists      -> `<command_candidates>|<command_found over the exists answers>`
//   D keys                                 -> engine mask
//   P sel ids servers                      -> collect_pick + need_line, or `e1` / `e2`
//   V labels slugs                         -> validate_ok
//   K server server                        -> same_def
//   X local manifest projects computer en win pathext path exists -> preview per item `state:copy:warn`
//   A sel def fail                         -> apply_action + apply_counts
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashSet;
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
fn hexb(s: &[u8]) -> String { format!("x{}", s.iter().map(|b| format!("{b:02x}")).collect::<String>()) }
fn items<'a>(w: &'a str, sep: char) -> Vec<&'a str> { if w == "_" { Vec::new() } else { w.split(sep).collect() } }
fn ints(w: &str) -> Vec<i64> { items(w, ',').iter().map(|x| x.parse().unwrap()).collect() }
fn texts(w: &str) -> Vec<String> { items(w, ',').iter().map(|x| unhex(x)).collect() }
fn lst(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }
fn join_texts(v: &[String]) -> String { lst(v.iter().map(|s| hexb(s.as_bytes())).collect()) }

struct Srv { label: String, slug: String, http: bool, target: String, args: Vec<String>, keys: Vec<String>, policy: String,
    cw: bool, proj: bool, scope: String, env: Vec<String>, head: Vec<String> }
fn srv(w: &str) -> Srv {
    let f: Vec<&str> = w.split('/').collect();
    let t = |x: &str| items(x, '.').iter().map(|s| unhex(s)).collect::<Vec<String>>();
    Srv { label: unhex(f[0]), slug: unhex(f[1]), http: f[2] == "1", target: unhex(f[3]), args: t(f[4]), keys: t(f[5]),
        policy: unhex(f[6]), cw: f[7] == "1", proj: f[8] == "1", scope: unhex(f[9]), env: t(f[10]), head: t(f[11]) }
}
fn srvs(w: &str) -> Vec<Srv> { items(w, ',').iter().map(|x| srv(x)).collect() }

// model results: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py fills OUTIMPL with the llvm impl)
trait Text { fn utf8(&self) -> &[u8]; }
impl Text for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

macro_rules! lane {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let mask = |keys: &Vec<String>| keys.iter().fold(0i64, |a, k| { let i = $m::engine_index(k); if i >= 0 { a | (1 << i) } else { a } });
        let found = |cmd: &str, win: bool, pathext: &str, path: &str, exists: &Vec<String>| -> (Vec<String>, bool) {
            let cands = $m::command_candidates(cmd, win, pathext, path);
            let answers: Vec<i64> = cands.iter().map(|c| exists.contains(c) as i64).collect();
            let f = $m::command_found($m::command_mode(cmd, win), &answers);
            (cands, f)
        };
        match w[0] {
            "C" => hexb($m::copy_title(&unhex(w[1]), &unhex(w[2]), w[3] == "1").utf8()),
            "T" => hexb($m::copy_server_label(&unhex(w[1]), &unhex(w[2]), w[3] == "1", &texts(w[4])).utf8()),
            "H" => ($m::has_secret_arg(&texts(w[1])) as u8).to_string(),
            "M" => {
                let (cands, f) = found(&unhex(w[1]), w[2] == "1", &unhex(w[3]), &unhex(w[4]), &texts(w[5]));
                format!("{}|{}", join_texts(&cands), f as u8)
            }
            "D" => mask(&texts(w[1])).to_string(),
            "P" => {
                let (sel, ids, ss) = (texts(w[1]), texts(w[2]), srvs(w[3]));
                let secret: Vec<i64> = ss.iter().map(|s| (!s.http && $m::has_secret_arg(&s.args)) as i64).collect();
                let r = $m::collect_pick(&sel, &ids, &secret);
                let r = r.as_slice();
                if r[0] != 0 {
                    format!("e{}", r[0])
                } else {
                    let (mut kept, mut excl, mut needs) = (Vec::new(), Vec::new(), Vec::new());
                    for &k in &r[1..] {
                        if k >= 0 { kept.push(&ss[k as usize]); } else { excl.push(hexb(ss[(-1 - k) as usize].label.as_bytes())); }
                    }
                    for s in &kept {
                        for n in s.env.iter().chain(s.head.iter()) { needs.push(hexb($m::need_line(&s.label, n).utf8())); }
                    }
                    format!("{}|{}|{}", lst(kept.iter().map(|s| hexb(s.label.as_bytes())).collect()), lst(excl), lst(needs))
                }
            }
            "V" => ($m::validate_ok(&texts(w[1]), &texts(w[2])) as u8).to_string(),
            "K" => {
                let (a, b) = (srv(w[1]), srv(w[2]));
                ($m::same_def(a.http, &a.target, &a.args, mask(&a.keys), &a.policy, a.cw, a.proj, &a.scope, &a.env, &a.head,
                    b.http, &b.target, &b.args, mask(&b.keys), &b.policy, b.cw, b.proj, &b.scope, &b.env, &b.head) as u8).to_string()
            }
            "X" => {
                let (local, man, names) = (srvs(w[1]), srvs(w[2]), texts(w[3]));
                let (computer, en, win, pathext, path, exists) = (unhex(w[4]), w[5] == "1", w[6] == "1", unhex(w[7]), unhex(w[8]), texts(w[9]));
                let l_labels: Vec<String> = local.iter().map(|s| s.label.clone()).collect();
                let l_slugs: Vec<String> = local.iter().map(|s| s.slug.clone()).collect();
                let m_labels: Vec<String> = man.iter().map(|s| s.label.clone()).collect();
                let mut states = Vec::new();
                for s in &man {
                    let e = $m::existing_index(&s.label, &s.slug, &l_labels, &l_slugs);
                    let same = e >= 0 && {
                        let l = &local[e as usize];
                        let proj = $m::scope_project(&s.scope, &names) >= 0;
                        let scope = if proj { s.scope.as_str() } else { "" };
                        $m::same_def(l.http, &l.target, &l.args, mask(&l.keys), &l.policy, l.cw, l.proj, &l.scope, &l.env, &l.head,
                            s.http, &s.target, &s.args, mask(&s.keys), &s.policy, s.cw, proj, scope, &s.env, &s.head)
                    };
                    states.push($m::preview_state(e, same));
                }
                let copies = $m::preview_copies(&m_labels, &l_labels, &states, &computer, en);
                let mut out = Vec::new();
                for (i, s) in man.iter().enumerate() {
                    let f = if !s.http && states[i] != 1 { found(&s.target, win, &pathext, &path, &exists).1 } else { true };
                    out.push(format!("{}:{}:{}", states[i], hexb(copies[i].as_bytes()), $m::preview_warn(!s.http, states[i], f) as u8));
                }
                lst(out)
            }
            "A" => {
                let (sel, def, fail) = (ints(w[1]), ints(w[2]), ints(w[3]));
                let actions: Vec<i64> = sel.iter().zip(&def).map(|(&s, &d)| $m::apply_action(s, d)).collect();
                let saved: Vec<i64> = actions.iter().zip(&fail).map(|(&a, &f)| ((a == 1 || a == 2) && f == 0) as i64).collect();
                let counts = $m::apply_counts(&actions, &saved);
                let marks: String = actions.iter().zip(&saved).map(|(&a, &s)| if a == 0 { 'n' } else if s == 1 { 'i' } else { 'e' }).collect();
                format!("{}|{}", counts.as_slice().iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","),
                    if marks.is_empty() { "_".to_string() } else { marks })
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

// has_secret_arg: n arg lists of 1..6 args (flags, KEY=value, plain values, 1/50 a token shape).
// copy_server_label: n labels (8..40 chars) over 200 taken names that hold the first tries of 1/4 of them.
// same_def: n pairs of stdio definitions (3 args, 2 env, 1 header) where 1/3 differ in one field.
struct P { args: Vec<Vec<String>>, labels: Vec<String>, taken: Vec<String>, defs: Vec<(Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>, Vec<String>)> }

fn data(n: usize) -> P {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let words = ["--port", "8080", "--verbose", "server.js", "-y", "@scope/pkg", "--api-key", "abc", "MODE=fast", "--name", "x"];
    let mut args = Vec::new();
    for _ in 0..n {
        let r = xs(&mut s);
        let k = 1 + (r % 6) as usize;
        let mut v: Vec<String> = (0..k).map(|j| words[((r >> (8 + 4 * j)) % words.len() as u64) as usize].to_string()).collect();
        if (r >> 40) % 50 == 0 { v.push("sk-abcdefgh1234".into()); }
        args.push(v);
    }
    let mut labels = Vec::new();
    let mut taken = Vec::new();
    for i in 0..n {
        let r = xs(&mut s);
        let len = 8 + (r % 33) as usize;
        labels.push((0..len).map(|j| (b'a' + ((r >> (j % 50)) % 26) as u8) as char).collect::<String>());
        if i % 4 == 0 && taken.len() < 200 { taken.push(hand::copy_server_label(&labels[i], "mac-mini", true, &Vec::new())); }
    }
    while taken.len() < 200 { taken.push(format!("other {}", taken.len())); }
    let mut defs = Vec::new();
    for i in 0..n {
        let a = vec!["-y".to_string(), format!("pkg{}", i % 97), "--stdio".to_string()];
        let e = vec![format!("KEY_{}", i % 7), "TOKEN".to_string()];
        let h = vec!["Authorization".to_string()];
        let (mut b, mut f, g) = (a.clone(), e.clone(), h.clone());
        match i % 9 { 0 => b[2] = "--http".into(), 3 => f.reverse(), 6 => f[0] = "OTHER".into(), _ => {} }
        defs.push((a, e, h, b, f, g));
    }
    P { args, labels, taken, defs }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let x = data(n);
    let xp = &x;
    let m = (n / 100).max(1);
    let lanes: Vec<(&str, usize, Box<dyn Fn() -> u64>)> = vec![
        ("secret_hand", n, Box::new(move || xp.args.iter().map(|a| hand::has_secret_arg(black_box(a)) as u64).sum())),
        ("secret_pruv", n, Box::new(move || xp.args.iter().map(|a| sol::has_secret_arg(black_box(a)) as u64).sum())),
        ("label_hand", m, Box::new(move || xp.labels[..m].iter().map(|l| hand::copy_server_label(black_box(l), "mac-mini", true, &xp.taken).utf8().len() as u64).sum())),
        ("label_pruv", m, Box::new(move || xp.labels[..m].iter().map(|l| sol::copy_server_label(black_box(l), "mac-mini", true, &xp.taken).utf8().len() as u64).sum())),
        ("same_hand", n, Box::new(move || xp.defs.iter().map(|d| hand::same_def(false, "npx", black_box(&d.0), 3, "ask", false, false, "", &d.1, &d.2,
            false, "npx", &d.3, 3, "ask", false, false, "", &d.4, &d.5) as u64).sum())),
        ("same_pruv", n, Box::new(move || xp.defs.iter().map(|d| sol::same_def(false, "npx", black_box(&d.0), 3, "ask", false, false, "", &d.1, &d.2,
            false, "npx", &d.3, 3, "ask", false, false, "", &d.4, &d.5) as u64).sum())),
    ];
    for (name, size, f) in lanes.iter() {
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
        let md = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{size},\"median_ns\":{md},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{s}}}",
            md as f64 / *size as f64);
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
