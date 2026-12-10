#![allow(dead_code, unused_imports)]
// LMAP-J / LMAP-AAE harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Strings come hex-encoded (empty = "-").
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

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! lane {
    ($m:ident, $n:ident) => {
        pub mod $n {
            use super::super::{unhex, $m as m};
            pub fn error(e: m::SettingsError) -> &'static str {
                match e { m::SettingsError::PeerOffline => "peer-offline", m::SettingsError::PeerOutdated => "peer-outdated",
                          m::SettingsError::Denied => "denied", m::SettingsError::Failed => "failed" }
            }
            /// -1 none, 0..3 the settings error the rejection carries.
            pub fn carried(k: i64) -> Option<m::SettingsError> {
                match k { 0 => Some(m::SettingsError::PeerOffline), 1 => Some(m::SettingsError::PeerOutdated),
                          2 => Some(m::SettingsError::Denied), 3 => Some(m::SettingsError::Failed), _ => None }
            }
            /// `compare`'s error (t), `usable` and the `peers` listing as one number: t*100 + usable*10 + listing.
            pub fn peer(local: bool, present: bool, phase: &str, features: &Vec<String>, permission: &str, participant: bool) -> u64 {
                let t = match m::target_check(local, present, phase, features, permission, participant) {
                    Ok(()) => 0,
                    Err(m::SettingsError::PeerOffline) => 1,
                    Err(m::SettingsError::PeerOutdated) => 2,
                    Err(m::SettingsError::Denied) => 3,
                    Err(m::SettingsError::Failed) => 4,
                };
                let usable = m::target_check(false, present, phase, features, permission, participant).is_ok() as u64;
                let listing = match m::peer_listing(present, phase, features) {
                    m::Listing::Offline => 0, m::Listing::Unsupported => 1, m::Listing::Supported => 2 };
                t * 100 + usable * 10 + listing
            }
            fn op(name: &str) -> m::Op {
                match name {
                    "Add" => m::Op::Add, "AddStaged" => m::Op::AddStaged, "Focus" => m::Op::Focus,
                    "DestroyContents" => m::Op::DestroyContents, "DestroyWindow" => m::Op::DestroyWindow,
                    "Remove" => m::Op::Remove, "IsLive" => m::Op::IsLive, "Activate" => m::Op::Activate,
                    "LastFocused" => m::Op::LastFocused, "LastFocusedOf" => m::Op::LastFocusedOf,
                    _ => panic!("bad op {name}"),
                }
            }
            /// One event token: op,window,contents,page,target hex,replacing page (-1 none),replacing contents.
            pub fn event(token: &str) -> m::Event {
                let f: Vec<&str> = token.split(',').collect();
                let num = |i: usize| f[i].parse::<u64>().unwrap();
                let replacing = if f[5] == "-1" { None } else { Some(m::PageRef { page_id: num(5), contents_id: num(6) }) };
                m::Event { op: op(f[0]), window: num(1), contents: num(2), page: num(3), target: unhex(f[4]), replacing }
            }
            pub fn session(tokens: &[&str]) -> String {
                let events: Vec<m::Event> = tokens.iter().map(|t| event(t)).collect();
                m::registry_session(&events).iter().map(|r| match *r {
                    m::Reply::Added(p) => format!("a{p}"),
                    m::Reply::Flag(ok) => (if ok { "t" } else { "f" }).to_string(),
                    m::Reply::Last(p) => p.to_string(),
                    m::Reply::NoPage => "n".to_string(),
                    m::Reply::Unit => "-".to_string(),
                }).collect::<Vec<_>>().join(" ")
            }
            /// A long session over 32 contents ids and 8 windows: adds (some staged), focus, activate, lastFocused;
            /// nothing destroyed.
            pub fn perf_events(n: usize) -> Vec<m::Event> {
                const T: [&str; 3] = ["local", "host-a", "host-b"];
                let mut s: u64 = 0x2545F4914F6CDD1D;
                let mut page = [0u64; 33];
                let mut next = 0u64;
                (0..n).map(|_| {
                    let r = super::super::xs(&mut s);
                    let kind = r % 10;
                    let contents = 1 + (r >> 16) % 32;
                    let mut e = m::Event { op: m::Op::Focus, window: (r >> 8) % 8, contents, page: 0, target: String::new(), replacing: None };
                    let target = T[(r >> 28) as usize % 3];
                    let odd = (r >> 24) & 1 == 1;
                    if kind < 3 {
                        e.op = if odd { m::Op::AddStaged } else { m::Op::Add };
                        e.target = target.to_string();
                        next += 1;
                        page[contents as usize] = next;
                    } else if kind < 6 {
                        e.op = m::Op::Focus;
                    } else if kind < 8 {
                        e.op = m::Op::Activate;
                        e.page = page[contents as usize];
                        let o = 1 + (r >> 32) % 32;
                        e.replacing = Some(m::PageRef { page_id: page[o as usize], contents_id: o });
                    } else if odd {
                        e.op = m::Op::LastFocusedOf;
                        e.target = target.to_string();
                    } else {
                        e.op = m::Op::LastFocused;
                    }
                    e
                }).collect()
            }
            pub fn run_session(events: &Vec<m::Event>) -> u64 {
                m::registry_session(events).iter().map(|r| match *r {
                    m::Reply::Added(p) => p * 3,
                    m::Reply::Flag(ok) => ok as u64 + 1,
                    m::Reply::Last(p) => p * 7,
                    m::Reply::NoPage => 5,
                    m::Reply::Unit => 0,
                }).sum()
            }
        }
    };
}
mod show {
    lane!(hand, hand);
    lane!(sol, sol);
}

// S <local> <present> <phase> <permission> <participant> <count> <feature>...
// E <app code> <carried error -1..3>
// R <count> <event>...
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "S" => {
            let (local, present, part) = (w[1] == "1", w[2] == "1", w[5] == "1");
            let (phase, perm) = (unhex(w[3]), unhex(w[4]));
            let features: Vec<String> = w[7..].iter().map(|x| unhex(x)).collect();
            assert_eq!(features.len(), w[6].parse::<usize>().unwrap());
            format!("{}|{}", show::hand::peer(local, present, &phase, &features, &perm, part),
                show::sol::peer(local, present, &phase, &features, &perm, part))
        }
        "E" => {
            let app = unhex(w[1]);
            let k: i64 = w[2].parse().unwrap();
            format!("{}|{}", show::hand::error(hand::error_of(&app, show::hand::carried(k))),
                show::sol::error(sol::error_of(&app, show::sol::carried(k))))
        }
        "R" => {
            assert_eq!(w.len() - 2, w[1].parse::<usize>().unwrap());
            format!("{}|{}", show::hand::session(&w[2..]), show::sol::session(&w[2..]))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
struct PeerIn { local: bool, present: bool, phase: &'static str, features: Vec<String>, perm: &'static str, part: bool }

fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn peer_inputs(n: usize) -> Vec<PeerIn> {
    const PH: [&str; 4] = ["connected", "connected", "connecting", "closed"];
    const FEAT: [&str; 6] = ["remote-screen", "files", "settings-compare", "terminal", "settings-compar", "ai"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| {
        let r = xs(&mut s);
        let k = (r % 6) as usize;
        let features = (0..k).map(|j| FEAT[(r as usize >> 8).wrapping_add(j * 5) % 6].to_string()).collect();
        PeerIn { local: r & 0xff == 0, present: r & 0x700 != 0, phase: PH[(r >> 12) as usize % 4], features,
            perm: if r & 0x10000 != 0 { "full" } else { "view-only" }, part: r & 0x60000 == 0 }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let ins = peer_inputs(n);
    let hand_events = show::hand::perf_events(n);
    let sol_events = show::sol::perf_events(n);
    let lanes: [(&str, &dyn Fn() -> u64); 4] = [
        ("settings_hand", &|| ins.iter().map(|p| {
            hand::target_check(black_box(p.local), p.present, p.phase, &p.features, p.perm, p.part).is_ok() as u64 * 8
                + hand::peer_listing(black_box(p.present), p.phase, &p.features) as u64 }).sum()),
        ("settings_pruv", &|| ins.iter().map(|p| {
            sol::target_check(black_box(p.local), p.present, p.phase, &p.features, p.perm, p.part).is_ok() as u64 * 8
                + sol::peer_listing(black_box(p.present), p.phase, &p.features) as u64 }).sum()),
        ("registry_hand", &|| show::hand::run_session(black_box(&hand_events))),
        ("registry_pruv", &|| show::sol::run_session(black_box(&sol_events))),
    ];
    // hand and Pruv alternate within each round; allocations and peak heap are those of one more run of the lane
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for (_, f) in pair { black_box(f()); }
        for r in 0..rounds {
            for step in 0..2 {
                let k = (r + step) % 2;
                let t = Instant::now();
                sums[k] = black_box((pair[k].1)());
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for k in 0..2 {
            let (name, f) = pair[k];
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            black_box(f());
            let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs\":{allocs},\"peak\":{peak},\"check\":{}}}", sums[k]);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
