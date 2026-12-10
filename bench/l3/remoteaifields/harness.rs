#![allow(dead_code)]
// One case per stdin line, `<hand>|<pruv>` on stdout. Text travels as UTF-8 hex; rows as comma lists (`-` = empty).
// Conversions between the case text and the hand / Pruv types happen only here.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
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

fn unhex(token: &str) -> String {
    if token == "-" { return String::new(); }
    let bytes: Vec<u8> = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// A String result is a String on rs/rust and a PruvText on rs/llvm; both are read as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn hex<T: Text>(text: &T) -> String {
    let bytes = text.bytes();
    if bytes.is_empty() { return "-".to_owned(); }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn list(word: &str) -> impl Iterator<Item = &str> {
    word.split(',').filter(|w| *w != "-")
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn flag(&mut self) -> bool { self.word() == "1" }
    fn text(&mut self) -> String { unhex(self.word()) }
}

// Peak resident set of this process (Linux VmHWM); 0 elsewhere, where the runner falls back to the child's rusage.
fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap()))
        .unwrap_or(0)
}

macro_rules! lane {
    ($m:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            use $m::{Device, Invite, InviteState, Listen, RemoteError, ServePhase, Settle, Tunnel};
            let error = |e: RemoteError| match e {
                RemoteError::DeviceIdInvalid => "DeviceIdInvalid".to_owned(),
                RemoteError::NameInvalid => "NameInvalid".to_owned(),
                RemoteError::DeviceGone => "DeviceGone".to_owned(),
            };
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "name_chars" => $m::name_chars().to_string(),
                "os_chars" => $m::os_chars().to_string(),
                "version_chars" => $m::version_chars().to_string(),
                "detail_chars" => $m::detail_chars().to_string(),
                "check_rows" => $m::check_rows().to_string(),
                "device_id_max" => $m::device_id_max().to_string(),
                "listen_state" => {
                    let door = input.flag();
                    let tailscale = Tunnel { enabled: input.flag(), listening: input.flag() };
                    let cloudflare = Tunnel { enabled: input.flag(), listening: input.flag() };
                    match $m::listen_state(door, tailscale, cloudflare) {
                        None => "none".to_owned(),
                        Some(Listen::Ok) => "ok".to_owned(),
                        Some(Listen::Failed(t, c)) => format!("failed:{}{}", u8::from(t), u8::from(c)),
                    }
                }
                "revocable" => {
                    let devices: Vec<Device> = list(input.word()).map(|w| Device { revoked: w == "1" }).collect();
                    let invites: Vec<Invite> = list(input.word()).map(|w| Invite {
                        state: match w {
                            "open" => InviteState::Open,
                            "used" => InviteState::Used,
                            "expired" => InviteState::Expired,
                            "revoked" => InviteState::Revoked,
                            other => panic!("unknown invite state {other}"),
                        },
                    }).collect();
                    let r = $m::revocable(&devices, &invites);
                    format!("{} {}", r.devices, r.invites)
                }
                "device_id_of" => match $m::device_id_of(input.flag(), &input.text()) {
                    Ok(()) => "ok".to_owned(),
                    Err(e) => error(e),
                },
                "name_of" => match $m::name_of(input.flag(), &input.text()) {
                    Ok(name) => format!("ok:{}", hex(&name)),
                    Err(e) => error(e),
                },
                "needs_human" => {
                    let phase = match input.word() {
                        "missing" => ServePhase::Missing,
                        "stopped" => ServePhase::Stopped,
                        "needs-login" => ServePhase::NeedsLogin,
                        "needs-machine-auth" => ServePhase::NeedsMachineAuth,
                        "ready" => ServePhase::Ready,
                        "on" => ServePhase::On,
                        "conflict" => ServePhase::Conflict,
                        "needs-approval" => ServePhase::NeedsApproval,
                        "denied" => ServePhase::Denied,
                        "error" => ServePhase::Error,
                        other => panic!("unknown phase {other}"),
                    };
                    u8::from($m::needs_human(phase, input.flag(), input.flag())).to_string()
                }
                "live_device" => {
                    let found = input.flag();
                    let revoked = input.flag();
                    match $m::live_device(found.then_some(Device { revoked })) {
                        Ok(()) => "ok".to_owned(),
                        Err(e) => error(e),
                    }
                }
                "settle" => match $m::settle(input.flag(), input.flag(), input.flag()) {
                    Settle::Fields => "Fields".to_owned(),
                    Settle::Rethrow => "Rethrow".to_owned(),
                    Settle::Partial => "Partial".to_owned(),
                },
                op => panic!("unknown operation {op}"),
            }
        }

        // (ns per call, allocations per call, peak heap bytes above the inputs)
        fn $bench(cell: &str) -> (f64, f64, u64) {
            use $m::{Device, Invite, InviteState, ServePhase, Tunnel};
            let at_limit = format!("\u{feff}{}\u{200a}", "😀".repeat(40));
            let over_limit = format!("{}x\u{3000}", "😀".repeat(40));
            let devices: Vec<Device> = (0..4096).map(|i| Device { revoked: i % 3 == 0 }).collect();
            let invites: Vec<Invite> = (0..4096).map(|i| Invite {
                state: if i % 2 == 0 { InviteState::Open } else { InviteState::Used },
            }).collect();
            let iterations: u32 = match cell { "name_of-M" => 50_000, "revocable-L" => 5_000, _ => 2_000_000 };
            let allocs = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let start = Instant::now();
            match cell {
                "name_of-M" => {
                    for i in 0..iterations {
                        let text = if i & 1 == 0 { &at_limit } else { &over_limit };
                        let _ = black_box($m::name_of(black_box(true), black_box(text.as_str())));
                    }
                }
                "needs_human-tiny" => {
                    for i in 0..iterations {
                        black_box($m::needs_human(black_box(ServePhase::Conflict), black_box(i & 1 != 0), black_box(false)));
                    }
                }
                "listen_state-tiny" => {
                    for i in 0..iterations {
                        black_box($m::listen_state(black_box(i & 1 == 0),
                            black_box(Tunnel { enabled: true, listening: i & 2 == 0 }),
                            black_box(Tunnel { enabled: true, listening: i & 4 == 0 })));
                    }
                }
                "revocable-L" => {
                    for _ in 0..iterations {
                        black_box($m::revocable(black_box(&devices), black_box(&invites)));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            let ns = start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations);
            let per_call = (ALLOCS.load(Ordering::Relaxed) - allocs) as f64 / f64::from(iterations);
            (ns, per_call, PEAK.load(Ordering::Relaxed) - live)
        }
    };
}

lane!(hand, hand_case, hand_bench);
lane!(sol, pruv_case, pruv_bench);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        let (ns, allocs, peak) = bench(&args[3]);
        println!("{ns} {} {allocs} {peak}", peak_kib());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
