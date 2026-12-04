#![allow(dead_code, unused_imports)]
// LMAP-BE harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<bool>` entry param is `&Vec<bool>` on
// rs/rust and `&PruvOwned<bool>` on rs/llvm and a `String` result is a `String` / `PruvOwned<u8>`, so run.py fills
// the SOLGLUE slot with the builder and the OUTIMPL slot with the llvm result impl. `Vec<String>` params and results
// are std on both backends.
// Line formats (every text a chunk recipe: `-` or `<hex>*<count>` joined by `,`; flags 0|1):
//   R <name>                         -> `<env>,<header>,<forbidden>` (the three field-rule fns)
//   K <server id> <kind> <name>      -> the key as hex          O <server id> <part> -> the key as hex
//   S <server id> <env: `-` or `<hex>:<secret>` joined by `/`> <headers: same> -> `<count>|<keys hex ,-joined>`
//   L <slug> -> code      N <name> <header> -> `<code>|<shown hex>`      B <label> -> the base as hex
//   V <name> <has rule> <rule policy> <rule fp> <fp> <default policy> <confirm writes> <has annotations> <read only>
//     -> `<verdict>,<changed>`
//   T <config text> -> `<count>|<names hex ,-joined>`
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

// A text result on a lane, as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

// hand: the bool slice is built as a Vec and passed as `&[bool]`
fn hand_b(v: &[bool]) -> Vec<bool> { v.to_vec() }
@SOLGLUE@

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

// fields `-` or `<hex>:<0|1>` joined by `/` -> (names, secret flags)
fn fields(t: &str) -> (Vec<String>, Vec<bool>) {
    let (mut n, mut s) = (Vec::new(), Vec::new());
    if t == "-" { return (n, s); }
    for item in t.split('/') {
        let (h, f) = item.split_once(':').unwrap();
        n.push(if h.is_empty() { String::new() } else { unhex(h) });
        s.push(f == "1");
    }
    (n, s)
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { text_of(self.next()) }
}

// One case on one lane: `$m` the module, `$b` its bool list builder. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $b:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "R" => {
                let n = t.text();
                format!("{},{},{}", $m::env_name(&n) as u8, $m::header_name(&n) as u8, $m::forbidden_header(&n) as u8)
            }
            "K" => {
                let id = t.text();
                let kind = t.int();
                let n = t.text();
                hx($m::mcp_secret_key(&id, kind, &n).bytes())
            }
            "O" => {
                let id = t.text();
                hx($m::mcp_oauth_secret_key(&id, t.int()).bytes())
            }
            "S" => {
                let id = t.text();
                let (en, es) = fields(t.next());
                let (hn, hs) = fields(t.next());
                let (es, hs) = ($b(&es), $b(&hs));
                list(&$m::mcp_secret_keys_of(&id, &en, &es, &hn, &hs))
            }
            "L" => $m::slug_problem(&t.text()).to_string(),
            "N" => {
                let n = t.text();
                let h = t.flag();
                format!("{}|{}", $m::field_name_problem(&n, h), hx($m::field_name_shown(&n, h).bytes()))
            }
            "B" => hx($m::label_slug_base(&t.text()).bytes()),
            "V" => {
                let name = t.text();
                let has_rule = t.flag();
                let rp = t.int();
                let rfp = t.text();
                let fp = t.text();
                let dp = t.int();
                let (cw, ha, ro) = (t.flag(), t.flag(), t.flag());
                format!("{},{}", $m::tool_verdict(&name, has_rule, rp, &rfp, &fp, dp, cw, ha, ro),
                        $m::tool_changed(&name, has_rule, rp, &rfp, &fp) as u8)
            }
            "T" => list(&$m::codex_table_names(&t.text())),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` tools of one server: names `tool_<k>`, 16-hex fingerprints; every third tool has an allow rule (half of those
// with a stale fingerprint), every seventh an ask rule, every eleventh a deny rule; the server asks by default with
// confirmWrites, and half the tools are read-only.
struct Tools { names: Vec<String>, has: Vec<bool>, pol: Vec<i64>, rfp: Vec<String>, fp: Vec<String>, ann: Vec<bool>, ro: Vec<bool> }
fn tools(n: usize) -> Tools {
    let fp: Vec<String> = (0..n).map(|k| format!("{:016x}", (k as u64).wrapping_mul(0x9e3779b97f4a7c15))).collect();
    Tools {
        names: (0..n).map(|k| format!("tool_{k}")).collect(),
        has: (0..n).map(|k| k % 3 == 0 || k % 7 == 0 || k % 11 == 0).collect(),
        pol: (0..n).map(|k| if k % 11 == 0 { 2 } else if k % 3 == 0 { 0 } else { 1 }).collect(),
        rfp: (0..n).map(|k| if k % 6 == 0 { fp[k].clone() } else if k % 3 == 0 { format!("{:016x}", k) } else { String::new() }).collect(),
        fp,
        ann: (0..n).map(|k| k % 4 != 3).collect(),
        ro: (0..n).map(|k| k % 2 == 0).collect(),
    }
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
// `n` env fields and `n` header fields, every other one secret.
struct Fields { en: Vec<String>, es: Vec<bool>, hn: Vec<String>, hs: Vec<bool> }
fn fieldset(n: usize) -> Fields {
    Fields {
        en: (0..n).map(|k| format!("API_KEY_{k}")).collect(),
        es: (0..n).map(|k| k % 2 == 0).collect(),
        hn: (0..n).map(|k| format!("X-Token-{k}")).collect(),
        hs: (0..n).map(|k| k % 2 == 1).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Cell { tools: Tools, config: String, label: String, fields: Fields, reps: [usize; 4], tag: String }

macro_rules! lanes {
    ($m:ident, $b:ident, $c:expr, $tag:literal) => {{
        let c: &'static Cell = $c;
        let es = $b(&c.fields.es);
        let hs = $b(&c.fields.hs);
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("verdict_{}", $tag), c.reps[0], Box::new(move || {
                let t = &c.tools;
                let mut sum = 0u64;
                for _ in 0..c.reps[0] {
                    for k in 0..t.names.len() {
                        let v = $m::tool_verdict(black_box(&t.names[k]), t.has[k], t.pol[k], &t.rfp[k], &t.fp[k], 1, true, t.ann[k], t.ro[k]);
                        let ch = $m::tool_changed(&t.names[k], t.has[k], t.pol[k], &t.rfp[k], &t.fp[k]);
                        sum += v as u64 * 2 + ch as u64;
                    }
                }
                sum
            })),
            (format!("codex_{}", $tag), c.reps[1], Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..c.reps[1] {
                    let r = $m::codex_table_names(black_box(c.config.as_str()));
                    sum += r.len() as u64 + r.last().map(|x| x.len() as u64).unwrap_or(0);
                }
                sum
            })),
            (format!("label_{}", $tag), c.reps[2], Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..c.reps[2] {
                    sum += $m::label_slug_base(black_box(c.label.as_str())).bytes().len() as u64 + 1;
                }
                sum
            })),
            (format!("keysof_{}", $tag), c.reps[3], Box::new(move || {
                let f = &c.fields;
                let mut sum = 0u64;
                for _ in 0..c.reps[3] {
                    let r = $m::mcp_secret_keys_of(black_box("srv-0123456789abcdef"), &f.en, &es, &f.hn, &hs);
                    sum += r.len() as u64 + r.last().map(|x| x.len() as u64).unwrap_or(0);
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    // M: 32 tools, a 4 KB config, a 40-char label, 32+32 fields; L: 10,000 tools, 4 MB, 64 KB, 1,000+1,000.
    // The small cells repeat so one round is about as long as the large one.
    let (nt, nb, nl, nf) = if cell == "M" { (32, 4096, 40, 32) } else { (10_000, 4 << 20, 64 << 10, 1000) };
    let c: &'static Cell = Box::leak(Box::new(Cell {
        tools: tools(nt), config: config(nb), label: label(nl), fields: fieldset(nf),
        reps: [10_000 / nt, (4 << 20) / nb, (64 << 10) / nl * 8, (1000 / nf) * 4], tag: cell.into(),
    }));
    let mut all = lanes!(hand, hand_b, c, "hand");
    all.extend(lanes!(sol, sol_b, c, "pruv"));
    for (name, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_b, line), case!(sol, sol_b, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
