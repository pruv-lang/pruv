#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn bb<T: ?Sized>(x: &T) -> &T { black_box(x) }

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn lst(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }
fn hexlist(v: &[String]) -> String { lst(v.iter().map(|t| hex(t)).collect()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn opt_usize(s: Option<usize>) -> Option<usize> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn opt_usize(s: PruvOption<usize>) -> Option<usize> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;


trait Txt { fn txt(&self) -> String; }
impl Txt for String { fn txt(&self) -> String { self.clone() } }
#[cfg(llvm)]
impl Txt for crate::sol::pruv_owned::PruvOwned<u8> {
    fn txt(&self) -> String { String::from_utf8_lossy(self.as_slice()).into_owned() }
}
trait OptTxt { fn opt_txt(&self) -> Option<String>; }
impl OptTxt for Option<String> { fn opt_txt(&self) -> Option<String> { self.clone() } }
#[cfg(llvm)]
impl OptTxt for crate::sol::pruv_elements::PruvOption<crate::sol::pruv_owned::PruvOwned<u8>> {
    fn opt_txt(&self) -> Option<String> {
        match self { crate::sol::pruv_elements::PruvOption::None => None, crate::sol::pruv_elements::PruvOption::Some(v) => Some(v.txt()) }
    }
}
fn texts<T: Txt>(v: &[T]) -> Vec<String> { v.iter().map(|t| t.txt()).collect() }

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }



macro_rules! engine_fn {
    ($name:ident, $ty:ty) => {
        fn $name(i: usize) -> $ty {
            use $ty as E;
            match i { 0 => E::Codex, 1 => E::Claude, 2 => E::Grok, 3 => E::Opencode, 4 => E::Kiro,
                5 => E::Qwen, 6 => E::Agy, 7 => E::Gemini, 8 => E::Copilot, _ => E::Cursor }
        }
    };
}
engine_fn!(eng_hand, crate::hand::Engine);
engine_fn!(eng_top, crate::sol::Engine);
#[cfg(llvm)]
engine_fn!(eng_rec, crate::sol::pruv_elements::Engine);
#[cfg(not(llvm))]
use eng_top as eng_rec;

const GATES: [&str; 3] = ["0", "1", "2"];

fn db_hand(o: &Option<String>) -> Option<&str> { o.as_deref() }
fn db_sol(o: &Option<String>) -> &Option<String> { o }

#[derive(Clone, Default)]
struct St { count: usize, generation: u64, install: Option<String>, update: Option<String>, reserved: bool }
type Ho = (String, usize, Vec<u64>);

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:path, $rec:path, $conv:ident, $disc:ident, $db:path, $er:path, $ea:path) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $api as api;
            use $rec as rec;
            let to_state = |s: &St| rec::EngState {
                count: s.count, generation: s.generation, reserved: s.reserved,
                install_job: $conv::option(s.install.clone().map(|t| $conv::text(t))),
                update_job: $conv::option(s.update.clone().map(|t| $conv::text(t))),
            };
            let from_state = |s: &rec::EngState| St {
                count: s.count, generation: s.generation, reserved: s.reserved,
                install: s.install_job.opt_txt(), update: s.update_job.opt_txt(),
            };
            let to_holds = |h: &Vec<Ho>| $conv::vec(h.iter().map(|(s, e, r)| rec::Hold {
                session: $conv::text(s.clone()), engine: $er(*e), runs: $conv::vec(r.clone()),
            }).collect::<Vec<_>>());
            let from_holds = |v: &[rec::Hold]| -> Vec<Ho> {
                v.iter().map(|h| (h.session.txt(), $disc!(h.engine), h.runs.as_slice().to_vec())).collect()
            };
            let mut p = line.split_whitespace();
            match word(&mut p) {
                "S" => {
                    let mut st: Vec<St> = vec![St::default(); 10];
                    let mut holds: Vec<Ho> = Vec::new();
                    let mut run_counter: u64 = 0;
                    let mut children: Vec<(usize, bool)> = Vec::new();
                    let mut out: Vec<String> = Vec::new();
                    let note = |list: &[usize]| if list.is_empty() { "n=-".to_string() } else {
                        format!("n={}", list.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(",")) };
                    for _ in 0..num(&mut p) {
                        match word(&mut p) {
                            "bi" => {
                                let (e, job) = (num(&mut p), s(&mut p));
                                st[e] = from_state(&api::begin_install(&to_state(&st[e]), &job));
                                out.push("bi".into());
                            }
                            "ei" => {
                                let (e, job) = (num(&mut p), s(&mut p));
                                st[e] = from_state(&api::end_install(&to_state(&st[e]), &job));
                                out.push("ei".into());
                            }
                            "uu" => {
                                let (e, job, left) = (num(&mut p), s(&mut p), flag(&mut p));
                                let r = api::begin_update_if_idle(&to_state(&st[e]), &job, left);
                                st[e] = from_state(&r.state);
                                out.push(format!("uu:{}", r.ok as u8));
                            }
                            "rs" => {
                                let e = num(&mut p);
                                let r = api::reserve(&to_state(&st[e]));
                                st[e] = from_state(&r.state);
                                out.push(format!("rs:{}", r.ok as u8));
                            }
                            "rl" => {
                                let e = num(&mut p);
                                st[e] = from_state(&api::release_update(&to_state(&st[e])));
                                out.push("rl".into());
                            }
                            "ts" => {
                                let e = num(&mut p);
                                st[e] = from_state(&api::track_start(&to_state(&st[e])));
                                children.push((e, false));
                                out.push(format!("ts:{}", note(&[e])));
                            }
                            "tf" => {
                                let k = num(&mut p);
                                let mut notes = Vec::new();
                                if k < children.len() {
                                    let (e, done) = children[k];
                                    let r = api::track_finish(&to_state(&st[e]), done);
                                    st[e] = from_state(&r.state);
                                    children[k].1 = true;
                                    if r.ok { notes.push(e); }
                                }
                                out.push(format!("tf:{}", note(&notes)));
                            }
                            "ho" => {
                                let (e, sess, left, check) = (num(&mut p), s(&mut p), flag(&mut p), flag(&mut p));
                                run_counter += 1;
                                let hr = to_holds(&holds);
                                let o = api::hold_terminal(&to_state(&st[e]), left, check, &hr, &sess, $ea(e), run_counter);
                                let gate = $disc!(o.gate);
                                let mut notes = Vec::new();
                                if gate == 0 {
                                    for d in o.delta.as_slice() {
                                        let de = $disc!(d.engine);
                                        st[de].count = st[de].count + d.up - d.down;
                                        notes.push(de);
                                    }
                                    holds = from_holds(o.holds.as_slice());
                                }
                                out.push(format!("ho:{}:{}", GATES[gate], note(&notes)));
                            }
                            tag @ ("ra" | "rr") => {
                                let sess = s(&mut p);
                                let (has_run, run) = if tag == "rr" { (true, num(&mut p) as u64 + 1) } else { (false, 0) };
                                let hr = to_holds(&holds);
                                let o = api::release_terminal(&hr, &sess, has_run, run);
                                let mut notes = Vec::new();
                                for d in o.delta.as_slice() {
                                    let de = $disc!(d.engine);
                                    st[de].count = st[de].count + d.up - d.down;
                                    notes.push(de);
                                }
                                holds = from_holds(o.holds.as_slice());
                                out.push(format!("rt:{}", note(&notes)));
                            }
                            "q" => {
                                let (e, left, check) = (num(&mut p), flag(&mut p), flag(&mut p));
                                let hr = to_holds(&holds);
                                let state = to_state(&st[e]);
                                let c = api::child_counts(&state, &hr, $ea(e));
                                let free = $disc!(api::free_gate(&state, left, check));
                                let open = $disc!(api::openable_gate(&state, left, check));
                                out.push(format!("q:{}:{}:{}:{}:{}:{}:{}:{}", st[e].count, c.requests, c.terminals, api::locked(&state) as u8,
                                    api::install_only_job(&state).unwrap_or("-".into()), st[e].generation, GATES[free], GATES[open]));
                            }
                            other => panic!("unknown op {other}"),
                        }
                    }
                    (out.join("|"), 0, 0, 0)
                }
                "T" => {
                    // first: `c` (a child with a pid) or `e <is_wire> <code hex | ->`; abort: n / b / d; second the same as first
                    let mut attempt = |p: &mut Words| -> (bool, bool) {
                        if word(p) == "c" { return (true, false); }
                        let is_wire = flag(p);
                        let code = opt(p);
                        (false, api::start_failure(is_wire, $db(&code)))
                    };
                    let (started1, failure1) = attempt(&mut p);
                    let abort = word(&mut p).to_string();
                    let (started2, failure2) = attempt(&mut p);
                    let r = match $disc!(api::first_attempt(started1, failure1, abort == "b")) {
                        0 => "child1",
                        1 => "raw1",
                        2 => "stopped",
                        _ => match $disc!(api::after_wait(abort == "d")) {
                            0 => "stopped",
                            _ => match $disc!(api::second_attempt(started2, failure2)) { 0 => "child2", 1 => "fail2", _ => "raw2" },
                        },
                    };
                    (r.to_string(), 0, 0, 0)
                }
                "F" => {
                    let is_wire = flag(&mut p);
                    let code = opt(&mut p);
                    ((api::start_failure(is_wire, $db(&code)) as u8).to_string(), 0, 0, 0)
                }
                "C" => (($disc!(api::start_code(&s(&mut p)))).to_string(), 0, 0, 0),
                "N" => {
                    let (win32, acp, command) = (flag(&mut p), flag(&mut p), s(&mut p));
                    let flags = word(&mut p);
                    let r = if !api::needs_node(win32, acp, &command) { "direct".to_string() } else {
                        let present = $conv::vec(if flags == "-" { Vec::new() } else { flags.bytes().map(|b| b == b'1').collect::<Vec<bool>>() });
                        match $conv::opt_usize(api::node_pick(&present)) { Some(i) => format!("node:{i}"), None => "missing".to_string() }
                    };
                    (r, 0, 0, 0)
                }
                "PC" => {
                    // child_counts over `nh` holds of 4 runs, engines in turn
                    let (nh, e) = (num(&mut p), num(&mut p));
                    let holds: Vec<Ho> = (0..nh).map(|i| (format!("session-{i:06}"), i % 10, (0..4).map(|k| (i * 4 + k) as u64 + 1).collect())).collect();
                    let hr = to_holds(&holds);
                    let state = to_state(&St { count: nh * 4 + 5, ..St::default() });
                    run!(n, api::child_counts(bb(&state), bb(&hr), $ea(e)), |v| format!("{}:{}", v.requests, v.terminals))
                }
                "PH" => {
                    // a stream of `ne` hold / release calls over `ns` sessions through the table
                    let (ns, ne) = (num(&mut p), num(&mut p));
                    let sessions: Vec<String> = (0..ns).map(|i| format!("session-{i:06}")).collect();
                    let state = to_state(&St::default());
                    run!(n, {
                        let mut holds = $conv::vec(Vec::<rec::Hold>::new());
                        let (mut ups, mut downs) = (0usize, 0usize);
                        for i in 0..ne {
                            let sess = &sessions[(i * 7919 + 13) % ns];
                            let o = if i % 5 == 4 { api::release_terminal(bb(&holds), sess, false, 0) }
                                else if i % 5 == 3 { api::release_terminal(bb(&holds), sess, true, i as u64) }
                                else { api::hold_terminal(bb(&state), false, false, bb(&holds), sess, $ea((i / 3) % 10), i as u64 + 1) };
                            for d in o.delta.as_slice() { ups += d.up; downs += d.down; }
                            holds = o.holds;
                        }
                        (holds.as_slice().len(), ups, downs)
                    }, |v| format!("{}:{}:{}", v.0, v.1, v.2))
                }
                "PS" => {
                    let count = num(&mut p);
                    let names = ["EACCES", "ENOENT", "ETXTBSY", "EBUSY", "EPERM", "ENOEXEC", "EEXIST", "eacces"];
                    let codes: Vec<String> = (0..count).map(|i| names[i % 8].to_string()).collect();
                    run!(n, { let mut sum = 0usize; for c in &codes { sum += $disc!(api::start_code(c)); } sum }, |v| v.to_string())
                }
                "PN" => {
                    let (folders, reps) = (num(&mut p), num(&mut p));
                    let present = $conv::vec((0..folders).map(|i| i + 1 == folders).collect::<Vec<bool>>());
                    run!(reps, $conv::opt_usize(api::node_pick(bb(&present))), |v| format!("{v:?}"))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, crate::hand, crate::hand, native, disc_native, db_hand, eng_hand, eng_hand);
#[cfg(not(llvm))]
lane!(sol_case, crate::sol, crate::sol, abi, disc_abi, db_sol, eng_rec, eng_top);
#[cfg(llvm)]
lane!(sol_case, crate::sol, crate::sol::pruv_elements, abi, disc_abi, db_sol, eng_rec, eng_top);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
