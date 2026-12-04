#![allow(dead_code, unused_imports)]
// LMAP-BS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result types.
// Encodings as judge.mjs: text hex (`-` empty), text list `L` + hex items, bool 0 / 1. In case lines a text list is `-`
// or `k<hex>` items joined by `,`, and an optional text `u` (undefined) or a text.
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
// an optional text: (set, text); the port's `has` is "set and not empty" where the TS reads it as a truthy value
fn opt(h: &str) -> (bool, String) { if h == "u" { (false, String::new()) } else { (true, unhex(h)) } }
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn l_of<T: Text>(v: &[T]) -> String { "L".to_string() + &v.iter().map(|w| hx(w.text())).collect::<Vec<_>>().join(",") }
fn b(x: bool) -> String { (x as u8).to_string() }

// C | S key | H text | N win cwd value | U win cwd child parent | F 8 opts | D key cs xs lr | P win profile home
// | A win cwd value dirs | X win cwd v0 v1 v2 v3 dirs | K win cwd entry dirs | Q win cwd entries dirs
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let win = w.len() > 1 && w[1] == "1";
    let (h, p) = match w[0] {
        "C" => (l_of(&hand::xdg_keys()), l_of(&sol::xdg_keys())),
        "S" => {
            let k = unhex(w[1]);
            (b(hand::session_only(&k)) + "|" + &b(hand::runner_key(&k)), b(sol::session_only(&k)) + "|" + &b(sol::runner_key(&k)))
        }
        "H" => { let t = unhex(w[1]); (b(hand::profile_home_part(&t)), b(sol::profile_home_part(&t))) }
        "N" => {
            let (c, v) = (unhex(w[2]), unhex(w[3]));
            (hx(hand::normalize_dir(&v, &c, win).text()), hx(sol::normalize_dir(&v, &c, win).text()))
        }
        "U" => {
            let (c, x, y) = (unhex(w[2]), unhex(w[3]), unhex(w[4]));
            (b(hand::is_under(&x, &y, &c, win)), b(sol::is_under(&x, &y, &c, win)))
        }
        "F" => {
            let v: Vec<bool> = (1..9).map(|i| { let (s, t) = opt(w[i]); s && !t.is_empty() }).collect();
            (format!("{}|{}|{}", b(hand::claude_session(v[0], v[1], v[2])), b(hand::codex_session(v[3], v[4])), b(hand::lair_runner(v[5], v[6], v[7]))),
             format!("{}|{}|{}", b(sol::claude_session(v[0], v[1], v[2])), b(sol::codex_session(v[3], v[4])), b(sol::lair_runner(v[5], v[6], v[7]))))
        }
        "D" => {
            let (k, cs, xs, lr) = (unhex(w[1]), w[2] == "1", w[3] == "1", w[4] == "1");
            (b(hand::drop_key(&k, cs, xs, lr)), b(sol::drop_key(&k, cs, xs, lr)))
        }
        "P" => {
            let ((hp, tp), (hh, th)) = (opt(w[2]), opt(w[3]));
            (b(hand::fake_profile(win, hp, &tp)) + "|" + &b(hand::fake_home(hh, &th)),
             b(sol::fake_profile(win, hp, &tp)) + "|" + &b(sol::fake_home(hh, &th)))
        }
        "A" => {
            let (c, (_, v), d) = (unhex(w[2]), opt(w[3]), names(w[4]));
            let (x, y) = (b(hand::under_any(&v, &d, &c, win)), b(sol::under_any(&v, &d, &c, win)));
            (format!("{x}|{x}"), format!("{y}|{y}"))
        }
        "X" => {
            let (c, d) = (unhex(w[2]), names(w[7]));
            let (hk, sk) = (hand::xdg_keys(), sol::xdg_keys());
            let (mut ho, mut so): (Vec<&[u8]>, Vec<&[u8]>) = (Vec::new(), Vec::new());
            for i in 0..4 {
                let (_, v) = opt(w[3 + i]);
                if hand::under_any(&v, &d, &c, win) { ho.push(hk[i].text()); }
                if sol::under_any(&v, &d, &c, win) { so.push(sk[i].text()); }
            }
            let lx = |v: &Vec<&[u8]>| "L".to_string() + &v.iter().map(|t| hx(t)).collect::<Vec<_>>().join(",");
            (lx(&ho), lx(&so))
        }
        "K" => {
            let (c, e, d) = (unhex(w[2]), unhex(w[3]), names(w[4]));
            (b(hand::keep_path_entry(&e, &d, &c, win)), b(sol::keep_path_entry(&e, &d, &c, win)))
        }
        "Q" => {
            let (c, e, d) = (unhex(w[2]), names(w[3]), names(w[4]));
            (l_of(&hand::path_kept(&e, &d, &c, win)), l_of(&sol::path_kept(&e, &d, &c, win)))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// env names as an agent shell hands them down: session-only names, runner names and prefixes, account dirs, plain
// names (PATH, HOME, LAIR_NEXT_*, …)
fn perf_keys(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let pool = ["PATH", "HOME", "SHELL", "TERM", "LANG", "USER", "TMPDIR", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT",
                "CLAUDE_CODE_SSE_PORT", "CODEX_SANDBOX_NETWORK_DISABLED", "AI_AGENT", "CLAUDE_CONFIG_DIR", "CODEX_HOME",
                "LAIR_SESSION_ID", "LAIR_SESSION_IDX", "LAIR_NEXT_DATA_DIR", "LAIR_SERVICE", "LAIR_PROGRESS_FILE",
                "XDG_CONFIG_HOME", "NODE_OPTIONS", "SSH_AUTH_SOCK"];
    (0..n).map(|_| {
        let r = xs(&mut s);
        match r % 6 {
            0 => format!("LAIR_DELEGATION_{}", r % 97),
            1 => format!("LAIR_RUNNER_{}", r % 89),
            2 => format!("npm_config_{}", r % 83),
            _ => pool[(r % pool.len() as u64) as usize].to_string(),
        }
    }).collect()
}

// PATH entries: plain system / tool dirs, entries under the three dropped dirs, codex arg0 dirs, empty entries
fn perf_path(n: usize) -> Vec<String> {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let pool = ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/opt/homebrew/bin", "/Users/someone/.cargo/bin",
                "/Users/someone/.local/bin", "", "/Users/someone/Library/pnpm"];
    (0..n).map(|_| {
        let r = xs(&mut s);
        match r % 8 {
            0 => format!("/Users/someone/Library/Application Support/Lair/engine-homes/codex/p{}/bin", r % 7),
            1 => format!("/Users/someone/.codex/tmp/arg0/codex-arg0{}", r % 1000),
            2 => format!("/Users/someone/.claude-acc/{}/./bin/", r % 5),
            _ => pool[(r % pool.len() as u64) as usize].to_string(),
        }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let big = cell == "L";
    // M drop is one key; one call is below the timer's resolution, so the M cell is timed as 1,000 back-to-back
    // driver loops over that one key and reported per round of 1,000 (README "Perf")
    let (keys, reps) = if big { (perf_keys(10_000), 1) } else { (perf_keys(1), 1000) };
    let entries = perf_path(if big { 10_000 } else { 20 });
    let dirs: Vec<String> = vec!["/Users/someone/Library/Application Support/Lair/engine-homes/codex/p3".to_string(),
                                 "/Users/someone/.claude-acc/2".to_string(),
                                 "/Users/someone/Library/Application Support/Lair/engine-homes/codex".to_string()];
    let cwd = "/Users/someone/Projects/app";
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("drop_hand", Box::new(|| (0..reps).map(|_| keys.iter().enumerate()
            .filter(|(i, k)| hand::drop_key(black_box(k), i % 2 == 0, i % 3 == 0, i % 5 == 0)).count() as u64).sum())),
        ("drop_pruv", Box::new(|| (0..reps).map(|_| keys.iter().enumerate()
            .filter(|(i, k)| sol::drop_key(black_box(k), i % 2 == 0, i % 3 == 0, i % 5 == 0)).count() as u64).sum())),
        ("path_hand", Box::new(|| { let k = hand::path_kept(black_box(&entries), &dirs, cwd, false);
            k.iter().map(|e| e.text().len() as u64 + 1).sum() })),
        ("path_pruv", Box::new(|| { let k = sol::path_kept(black_box(&entries), &dirs, cwd, false);
            k.iter().map(|e| e.text().len() as u64 + 1).sum() })),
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
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
