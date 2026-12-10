#![allow(dead_code, unused_imports)]
// LMAP-FC harness (re-shaped by LMAP-AAS): `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times
// the smoke cells, hand and Pruv interleaved; `mem <lane>` runs one lane once and prints its allocations and peak heap.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. The harness is the host: it reads model_plan,
// picks the model list with account_list, calls model_change with the dep answers of the case, and writes the fields the
// result names, printing them as judge.mjs does. The integer codes of the case lines live only here.
// Line formats (texts hex UTF-8, `-` the empty text; kind 0 undefined, 1 null, 2 text; has 0/1; engine -1 undefined or
// the ENGINE_IDS position):
//   T <temporary> <engine>
//   K <explicit> <kind> <speed> <model> <list>
//   M <req engine> <sess engine> <temporary> <engine on> <acct kind> <acct> <sess has acct> <sess acct> <pickable>
//     <acct engine> <run as> <login ok> <effort kind> <answer kind> <answer> <sess has effort> <sess effort> <req model>
//     <sess model> <sess has speed> <sess speed> <assistant> <account list> <engine list>
//   E <has engine> <effort kind> <effort> <answer has> <answer> <sess has effort> <sess effort>
//   S <has engine> <speed kind> <speed> <sess model> <sess has acct> <sess acct> <sess has speed> <sess speed>
//     <account list> <engine list>
//   list: `<models> <speed ids>`, models `=` (none) or `<id>.<start>.<end>` joined by `/`, speed ids `=` or joined by `/`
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

const IDS: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{:02x}", b)).collect()
}
fn opt(s: Option<&str>) -> String { match s { Some(s) => hex(s), None => "~".to_string() } }
fn num(t: &str) -> i64 { t.parse().unwrap() }
fn text(has: &str, t: &str) -> Option<String> { if num(has) != 0 { Some(unhex(t)) } else { None } }

macro_rules! engine {
    ($m:ident, $k:expr) => {{
        use $m::Engine::*;
        let all = [Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor];
        let k: i64 = $k;
        if k < 0 { None } else { Some(all[k as usize]) }
    }};
}
macro_rules! given {
    ($m:ident, $kind:expr, $t:expr) => {
        match num($kind) { 0 => $m::Given::Absent, 1 => $m::Given::Null, _ => $m::Given::Text(unhex($t)) }
    };
}
macro_rules! list {
    ($m:ident, $models:expr, $ids:expr) => {{
        let ids: Vec<String> = if $ids == "=" { vec![] } else { $ids.split('/').map(unhex).collect() };
        let mut out: Vec<$m::ModelSpeeds> = Vec::new();
        if $models != "=" {
            for r in $models.split('/') {
                let f: Vec<&str> = r.split('.').collect();
                out.push($m::ModelSpeeds { id: unhex(f[0]), speeds: ids[num(f[1]) as usize..num(f[2]) as usize].to_vec() });
            }
        }
        out
    }};
}
// the text a kept speed index names
macro_rules! speed_text {
    ($m:ident, $list:expr, $model:expr, $k:expr) => {
        hex(&$list[$m::speeds_of(&$list, $model).unwrap()].speeds[$k])
    };
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "T" => match $m::temporary_engine(num(t[1]) != 0, engine!($m, num(t[2])).unwrap()) {
                None => "0".to_string(),
                Some($m::TempRefusal::Acp) => "2".to_string(),
                Some($m::TempRefusal::Grok) => "3".to_string(),
            },
            "K" => {
                let l = list!($m, t[5], t[6]);
                let model = unhex(t[4]);
                match $m::speed_pick(num(t[1]) != 0, &l, &model, &given!($m, t[2], t[3])) {
                    $m::SpeedPick::Refused => "R".to_string(),
                    $m::SpeedPick::Null => "~".to_string(),
                    $m::SpeedPick::Kept(k) => speed_text!($m, l, &model, k),
                }
            }
            "M" => {
                let req = $m::ModelRequest { engine: engine!($m, num(t[1])), account: given!($m, t[5], t[6]),
                    effort_given: num(t[13]) != 0, model: unhex(t[18]) };
                let sess = $m::SessionView { engine: engine!($m, num(t[2])), temporary: num(t[3]) != 0,
                    run_as: num(t[11]) != 0, account: text(t[7], t[8]), effort: text(t[16], t[17]), model: unhex(t[19]),
                    speed: text(t[20], t[21]), settings_assistant: num(t[22]) != 0 };
                let answer = unhex(t[15]);
                let deps = $m::DepAnswers { engine_on: num(t[4]) != 0, pickable: num(t[9]) != 0,
                    account_engine: engine!($m, num(t[10])), login_ok: num(t[12]) != 0,
                    effort: match num(t[14]) { 0 => $m::EffortAnswer::Null, 1 => $m::EffortAnswer::Text(answer.clone()),
                                               _ => $m::EffortAnswer::Refused } };
                let plan = $m::model_plan(&req, &sess);
                let request_text = unhex(t[6]);
                let account: Option<String> = match plan.account {
                    Some($m::AccountSource::Request) => Some(request_text.clone()),
                    Some($m::AccountSource::Session) => sess.account.clone(),
                    None => None,
                };
                let l = if $m::account_list(&account) { list!($m, t[23], t[24]) } else { list!($m, t[25], t[26]) };
                let r = $m::model_change(&req, &sess, &deps, &l);
                let mut out = match r {
                    $m::ModelOutcome::Refused(why) => format!("R{}", match why {
                        $m::ModelRefusal::EngineOff => 1, $m::ModelRefusal::TemporaryAcp => 2,
                        $m::ModelRefusal::TemporaryGrok => 3, $m::ModelRefusal::NotPickable => 4,
                        $m::ModelRefusal::AccountNotFound => 5, $m::ModelRefusal::LoginRemoved => 6,
                        $m::ModelRefusal::EffortRefused => 7 }),
                    $m::ModelOutcome::Same => "N".to_string(),
                    $m::ModelOutcome::Changed(effort_set, speed, engine, mode_engine, acct) => {
                        let eng = match engine.or(sess.engine) { Some(e) => IDS[e as usize], None => "~" };
                        let mode = match mode_engine { Some(e) => format!("mode-{}", IDS[e as usize]), None => "orig".to_string() };
                        let written = match acct {
                            Some($m::AccountSource::Request) => hex(&request_text),
                            Some($m::AccountSource::Session) => opt(sess.account.as_deref()),
                            None => "~".to_string(),
                        };
                        let speed = match speed { Some(k) => speed_text!($m, l, &req.model, k), None => "~".to_string() };
                        let effort = if effort_set { hex(&answer) } else { "~".to_string() };
                        format!("C {} {} {} {} {} {}", hex(&req.model), effort, speed, eng, mode, written)
                    }
                };
                if !matches!(r, $m::ModelOutcome::Refused(_)) || r == $m::ModelOutcome::Refused($m::ModelRefusal::EffortRefused) {
                    let dep = if plan.effort == $m::EffortDep::Explicit { "x" } else { "k" };
                    out += &format!(" |{}:{}", dep, opt(account.as_deref()));
                }
                out
            }
            "E" => {
                let answer = text(t[4], t[5]);
                match $m::effort_change(num(t[1]) != 0, &given!($m, t[2], t[3]), &answer, &text(t[6], t[7])) {
                    $m::EffortChange::Refused => "R".to_string(),
                    $m::EffortChange::Same => "N".to_string(),
                    $m::EffortChange::Set => format!("C {}", opt(answer.as_deref())),
                    $m::EffortChange::Delete => "C ~".to_string(),
                }
            }
            "S" => {
                let l = if $m::account_list(&text(t[5], t[6])) { list!($m, t[9], t[10]) } else { list!($m, t[11], t[12]) };
                let model = unhex(t[4]);
                match $m::speed_change(num(t[1]) != 0, &given!($m, t[2], t[3]), &l, &model, &text(t[7], t[8])) {
                    $m::SpeedChange::Refused => "R".to_string(),
                    $m::SpeedChange::Same => "N".to_string(),
                    $m::SpeedChange::Delete => "C ~".to_string(),
                    $m::SpeedChange::Set(k) => format!("C {}", speed_text!($m, l, &model, k)),
                }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf (smoke)
// L: speed_pick over one model's 8 speeds, 100,000 picks per round (the speed cycles through the 8 and one miss, keep and
// explicit alternating). M: model_change over 50 models of 4 speeds each, 1,000 requests per round (the requested model
// cycles through the 50 and one miss, the session speed through the first model's speeds).
// The arguments are built outside the timed region, in each lane's own types.
type Lane = (&'static str, usize, Box<dyn Fn() -> u64>);

macro_rules! pick_lane {
    ($m:ident) => {{
        let list: &'static Vec<$m::ModelSpeeds> = Box::leak(Box::new(vec![$m::ModelSpeeds {
            id: "model-family-000".to_string(), speeds: (0..8).map(|k| format!("speed-tier-{k}")).collect() }]));
        let picks: &'static Vec<$m::Given> = Box::leak(Box::new((0..9).map(|k|
            $m::Given::Text(if k < 8 { format!("speed-tier-{k}") } else { "speed-tier-x".to_string() })).collect()));
        Box::new(move || {
            let mut s = 0u64;
            for i in 0..100_000usize {
                s = s.wrapping_add(match $m::speed_pick(i & 1 == 1, black_box(list), "model-family-000", &picks[i % 9]) {
                    $m::SpeedPick::Refused => 100, $m::SpeedPick::Null => 101, $m::SpeedPick::Kept(k) => k as u64 });
            }
            s
        }) as Box<dyn Fn() -> u64>
    }};
}
macro_rules! change_lane {
    ($m:ident) => {{
        let list: &'static Vec<$m::ModelSpeeds> = Box::leak(Box::new((0..50).map(|k| $m::ModelSpeeds {
            id: format!("model-family-{k:03}"), speeds: (0..4).map(|s| format!("speed-{s}")).collect() }).collect()));
        let reqs: &'static Vec<$m::ModelRequest> = Box::leak(Box::new((0..51).map(|k| $m::ModelRequest {
            engine: engine!($m, 1), account: $m::Given::Absent, effort_given: false,
            model: if k == 50 { "model-missing".to_string() } else { format!("model-family-{k:03}") } }).collect()));
        let sessions: &'static Vec<$m::SessionView> = Box::leak(Box::new((0..5).map(|k| $m::SessionView {
            engine: engine!($m, 1), temporary: false, run_as: false, account: None, effort: Some("low".to_string()),
            model: "model-family-000".to_string(), speed: Some(format!("speed-{}", k % 4)), settings_assistant: false }).collect()));
        let deps: &'static $m::DepAnswers = Box::leak(Box::new($m::DepAnswers { engine_on: true, pickable: true,
            account_engine: engine!($m, 1), login_ok: true, effort: $m::EffortAnswer::Text("high".to_string()) }));
        Box::new(move || {
            let mut s = 0u64;
            for i in 0..1000usize {
                s = s.wrapping_add(match $m::model_change(&reqs[i % 51], &sessions[i % 5], black_box(deps), black_box(list)) {
                    $m::ModelOutcome::Refused(_) => 1000, $m::ModelOutcome::Same => 1001,
                    $m::ModelOutcome::Changed(_, speed, _, _, _) => 7 + speed.map_or(99, |k| k as u64) });
            }
            s
        }) as Box<dyn Fn() -> u64>
    }};
}

fn lanes() -> Vec<Lane> {
    vec![
        ("speed_pick_L_hand", 100_000, pick_lane!(hand)), ("speed_pick_L_pruv", 100_000, pick_lane!(sol)),
        ("model_change_M_hand", 1_000, change_lane!(hand)), ("model_change_M_pruv", 1_000, change_lane!(sol)),
    ]
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize) {
    let lanes = lanes();
    // rounds interleave the lanes so no lane keeps a fixed position after another lane's large free
    for (_, _, f) in lanes.iter() { black_box(f()); }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let t = Instant::now();
            checks[x] = black_box((lanes[x].2)());
            times[x].push(t.elapsed().as_nanos());
        }
    }
    for (x, (name, n, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"check\":{}}}", checks[x]);
    }
}

// one run of one lane: allocations, and the peak heap above what was live before the run
fn mem(name: &str) {
    let lanes = lanes();
    let (_, _, f) = lanes.iter().find(|l| l.0 == name).unwrap();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let l0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(l0, Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - l0);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        "mem" => mem(&args[2]),
        _ => panic!("usage: cases <file> | perf <rounds> | mem <lane>"),
    }
}
