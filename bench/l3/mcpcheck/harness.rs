#![allow(dead_code, unused_imports)]
// LMAP-AEB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell M|L>` times both lanes.
// Both back ends use the same typed input records and enums.
// Line formats (every text a chunk recipe: `-` or `<hex>*<count>` joined by `,`; flags 0|1):
//   R <name>                         -> `<env>,<header>,<forbidden>` (the three field-rule fns)
//   K <server id> <kind> <name>      -> the key as hex          O <server id> <part> -> the key as hex
//   S <server id> <env: `-` or `<hex>:<secret>` joined by `/`> <headers: same> -> `<count>|<keys hex ,-joined>`
//   L <slug> -> code      N <name> <header> -> `<code>|<shown hex>`      B <label> -> the base as hex
//   V <name> <has rule> <rule policy> <rule fp or ~> <fp> <default policy> <confirm writes> <read only>
//     -> `<verdict>,<changed>`
//   T <config text> -> `<count>|<names hex ,-joined>`
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(bytes: usize) {
    let live = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            grow(l.size());
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        System.dealloc(p, l);
    }

    unsafe fn realloc(&self, p: *mut u8, old: Layout, new: usize) -> *mut u8 {
        let p = System.realloc(p, old, new);
        if !p.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            LIVE.fetch_sub(old.size() as u64, Relaxed);
            grow(new);
        }
        p
    }
}

#[global_allocator]
static A: Counting = Counting;

trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { return "-".into(); } s.iter().map(|b| format!("{b:02x}")).collect() }
fn list(v: &[String]) -> String { format!("{}|{}", v.len(), v.iter().map(|s| hx(s.as_bytes())).collect::<Vec<_>>().join(",")) }

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

// Decode a list of fields directly into the selected lane's record type.
fn fields<T>(t: &str, make: impl Fn(String, bool) -> T) -> Vec<T> {
    if t == "-" {
        return Vec::new();
    }
    t.split('/').map(|item| {
        let (name, secret) = item.split_once(':').unwrap();
        make(unhex(name), secret == "1")
    }).collect()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> usize { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { text_of(self.next()) }
}

macro_rules! policy {
    ($m:ident, $code:expr) => {
        [$m::Policy::Allow, $m::Policy::Ask, $m::Policy::Deny][$code]
    };
}

macro_rules! verdict_code {
    ($m:ident, $value:expr) => {
        match $value {
            $m::Verdict::Allow => 0,
            $m::Verdict::Ask => 1,
            $m::Verdict::Deny => 2,
            $m::Verdict::Hidden => 3,
            $m::Verdict::AskWrite => 4,
        }
    };
}

fn optional_hex(s: Option<String>) -> String {
    s.as_deref().map_or_else(|| "-".into(), |s| hx(s.as_bytes()))
}

// One case on one lane. Only this transport layer interprets the numeric codes.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "R" => {
                let n = t.text();
                format!("{},{},{}", $m::env_name(&n) as u8, $m::header_name(&n) as u8, $m::forbidden_header(&n) as u8)
            }
            "K" => {
                let id = t.text();
                let kind = [$m::FieldKind::Env, $m::FieldKind::Header][t.int()];
                let n = t.text();
                hx($m::mcp_secret_key(&id, kind, &n).bytes())
            }
            "O" => {
                let id = t.text();
                let part = [$m::OAuthPart::Token, $m::OAuthPart::Client, $m::OAuthPart::ClientSecret][t.int()];
                hx($m::mcp_oauth_secret_key(&id, part).bytes())
            }
            "S" => {
                let id = t.text();
                let make = |name, secret| $m::McpField { name, secret };
                let env = fields(t.next(), make);
                let headers = fields(t.next(), make);
                list(&$m::mcp_secret_keys_of(&id, &env, &headers))
            }
            "L" => {
                let code = match $m::slug_problem(&t.text()) {
                    None => 0,
                    Some($m::SlugProblem::Format) => 1,
                    Some($m::SlugProblem::DoubleUnderscore) => 2,
                    Some($m::SlugProblem::EdgeUnderscore) => 3,
                    Some($m::SlugProblem::Reserved) => 4,
                };
                code.to_string()
            }
            "N" => {
                let name = t.text();
                let kind = [$m::FieldKind::Env, $m::FieldKind::Header][t.int()];
                let code = match $m::field_name_problem(&name, kind) {
                    None => 0,
                    Some($m::FieldProblem::BadHeaderName) => 1,
                    Some($m::FieldProblem::ForbiddenHeader) => 2,
                    Some($m::FieldProblem::BadEnvName) => 3,
                };
                format!("{code}|{}", optional_hex($m::field_name_shown(&name, kind)))
            }
            "B" => optional_hex($m::label_slug_base(&t.text())),
            "V" => {
                let name = t.text();
                let has_rule = t.flag();
                let policy = policy!($m, t.int());
                let raw_fp = t.next();
                let fingerprint = (raw_fp != "~").then(|| text_of(raw_fp));
                let rule = has_rule.then_some($m::ToolRule { policy, fingerprint });
                let fp = t.text();
                let default_policy = policy!($m, t.int());
                let (confirm_writes, read_only) = (t.flag(), t.flag());
                let verdict = $m::tool_verdict(&name, &rule, &fp, default_policy, confirm_writes, read_only);
                format!("{},{}", verdict_code!($m, verdict), $m::tool_changed(&name, &rule, &fp) as u8)
            }
            "T" => list(&$m::codex_table_names(&t.text())),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Tool<R> { name: String, rule: Option<R>, fp: String, read_only: bool }

fn tools<R>(n: usize, rule: impl Fn(usize, Option<String>) -> R) -> Vec<Tool<R>> {
    (0..n).map(|k| {
        let fp = format!("{:016x}", (k as u64).wrapping_mul(0x9e3779b97f4a7c15));
        let rule = if k % 11 == 0 {
            Some(rule(2, None))
        } else if k % 3 == 0 {
            let fingerprint = if k % 6 == 0 { fp.clone() } else { format!("{:016x}", k) };
            Some(rule(0, Some(fingerprint)))
        } else if k % 7 == 0 {
            Some(rule(1, None))
        } else {
            None
        };
        Tool { name: format!("tool_{k}"), rule, fp, read_only: k % 4 != 3 && k % 2 == 0 }
    }).collect()
}
// A config.toml of about `bytes` bytes: 64 distinct server tables (bare, quoted, sub-tables, comments) with values,
// comments and other tables between them, so the dedupe list stays at 64.
fn config(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 256);
    let mut k = 0usize;
    while s.len() < bytes {
        let id = k % 64;
        s.push_str(&format!("[mcp_servers.server_{id}]\r\ncommand = \"npx\"\nargs = [\"-y\", \"@scope/server-{id}\"]\n"));
        s.push_str(&format!("  [mcp_servers.\"서버 {id}\".env] # 환경\nKEY = \"value\"\n[profiles.default]\nmodel = \"x\"\n"));
        s.push_str(&format!("[mcp_servers.'quoted-{id}']\n# [mcp_servers.commented]\n[mcp_servers.bad name]\n\n"));
        k += 1;
    }
    s
}
// A label of about `bytes` bytes: words, punctuation, non-ASCII and underscore runs.
fn label(bytes: usize) -> String {
    let unit = "My Docs Server -- 서버 (beta) __v2__ ";
    let mut s = String::with_capacity(bytes + unit.len());
    while s.len() < bytes { s.push_str(unit); }
    s
}
fn median(mut v: Vec<u128>) -> u128 {
    v.sort_unstable();
    v[v.len() / 2]
}

struct Cell {
    nt: usize,
    nf: usize,
    config: String,
    label: String,
    reps: [usize; 4],
}

macro_rules! lanes {
    ($m:ident, $c:expr) => {{
        let c = $c;
        let tools = tools(c.nt, |code, fingerprint| $m::ToolRule { policy: policy!($m, code), fingerprint });
        let env: Vec<_> = (0..c.nf).map(|k| $m::McpField { name: format!("API_KEY_{k}"), secret: k % 2 == 0 }).collect();
        let headers: Vec<_> = (0..c.nf).map(|k| $m::McpField { name: format!("X-Token-{k}"), secret: k % 2 == 1 }).collect();
        let lanes: Vec<(&str, usize, Box<dyn Fn() -> u64>)> = vec![
            ("verdict", c.reps[0], Box::new(move || {
                let mut sum = 0;
                for _ in 0..c.reps[0] {
                    for t in &tools {
                        let v = $m::tool_verdict(black_box(&t.name), &t.rule, &t.fp, $m::Policy::Ask, true, t.read_only);
                        let ch = $m::tool_changed(black_box(&t.name), &t.rule, &t.fp);
                        sum += verdict_code!($m, v) as u64 * 2 + ch as u64;
                    }
                }
                sum
            })),
            ("codex", c.reps[1], Box::new(move || {
                let mut sum = 0;
                for _ in 0..c.reps[1] {
                    let names = $m::codex_table_names(black_box(c.config.as_str()));
                    sum += names.len() as u64 + names.last().map_or(0, |x| x.len() as u64);
                }
                sum
            })),
            ("label", c.reps[2], Box::new(move || {
                let mut sum = 0;
                for _ in 0..c.reps[2] {
                    let base = $m::label_slug_base(black_box(c.label.as_str()));
                    sum += base.as_ref().map_or(0, String::len) as u64 + 1;
                }
                sum
            })),
            ("keysof", c.reps[3], Box::new(move || {
                let mut sum = 0;
                for _ in 0..c.reps[3] {
                    let keys = $m::mcp_secret_keys_of(black_box("srv-0123456789abcdef"), &env, &headers);
                    sum += keys.len() as u64 + keys.last().map_or(0, |x| x.len() as u64);
                }
                sum
            })),
        ];
        lanes
    }};
}

fn perf(rounds: usize, cell: &str) {
    // M: 32 tools, a 4 KB config, a 40-char label, 32+32 fields. L: 10,000 tools, 4 MB, 64 KB, 1,000+1,000.
    let (nt, nb, nl, nf) = if cell == "M" { (32, 4096, 40, 32) } else { (10_000, 4 << 20, 64 << 10, 1000) };
    let c = Cell {
        nt, nf, config: config(nb), label: label(nl),
        reps: [10_000 / nt, (4 << 20) / nb, (64 << 10) / nl * 8, (1000 / nf) * 4],
    };
    let hand = lanes!(hand, &c);
    let pruv = lanes!(sol, &c);
    for ((name, calls, hand), (_, _, pruv)) in hand.iter().zip(&pruv) {
        let lanes = [("hand", hand), ("pruv", pruv)];
        for &(_, run) in &lanes {
            black_box(run());
        }
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut allocs = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut peaks = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut check = [0; 2];
        for i in 0..rounds {
            let order = if i % 2 == 0 { [0, 1] } else { [1, 0] };
            for lane in order {
                let before = ALLOCS.load(Relaxed);
                let baseline = LIVE.load(Relaxed);
                PEAK.store(baseline, Relaxed);
                let start = Instant::now();
                check[lane] = black_box(lanes[lane].1());
                let ns = start.elapsed().as_nanos();
                let n = ALLOCS.load(Relaxed) - before;
                let peak = PEAK.load(Relaxed) - baseline;
                times[lane].push(ns);
                allocs[lane].push(u128::from(n));
                peaks[lane].push(u128::from(peak));
            }
        }
        for (j, (lane, _)) in lanes.iter().enumerate() {
            println!("{{\"lane\":\"{name}_{lane}\",\"n\":\"{cell}\",\"median_ns\":{},\"calls\":{calls},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
                median(std::mem::take(&mut times[j])), median(std::mem::take(&mut allocs[j])),
                median(std::mem::take(&mut peaks[j])), check[j]);
        }
    }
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
