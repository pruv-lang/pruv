#![allow(dead_code, unused_imports)]
// LMAP-BY harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <folders> <extra> <roots>` times
// both lanes. The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv `String` result is a std String on rs/rust
// and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl). Vec<String>
// params are `&Vec<String>`; Vec<String> / Option<String> results are std types on both backends.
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the judge prints it: hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn list(xs: &[String]) -> String {
    let s: Vec<String> = xs.iter().map(|x| format!("k{}", dig(x.as_bytes()))).collect();
    if s.is_empty() { "-".into() } else { s.join(",") }
}
fn flag(w: &str) -> bool { w == "1" }

// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// B <home> <platform>                                   commonBinFolders: list
// P <cur> <delim> <hg> <guard> <prepend> <extra> <home> <platform>
//                                                       withEngineFolders: `N` (env unchanged) or `S<PATH dig>`
// R <w> <bin> <scope> <name>                            npmPackageRoots: list
// F / A / W <w> <text>                                  claudeNativeFile / appDataNpmBin / wingetLinksDir: dig
// X <w> <root> <arm> <platform>                         codexNativeCandidates: list
// S <field> <home> <app> <local>                        windowsPathAssemblySample()[field]: dig
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "B" => list(&$m::common_bin_folders(&unhex(w[1]), w[2].parse().unwrap())),
            "P" => {
                let common = $m::common_bin_folders(&unhex(w[7]), w[8].parse().unwrap());
                match $m::path_with_folders(&unhex(w[1]), &unhex(w[2]), flag(w[3]), &unhex(w[4]), &hex_list(w[5]),
                                            &hex_list(w[6]), &common) {
                    None => "N".to_string(),
                    Some(p) => format!("S{}", dig(text(p).as_bytes())),
                }
            }
            "R" => list(&$m::npm_package_roots(flag(w[1]), &unhex(w[2]), &unhex(w[3]), &unhex(w[4]))),
            "F" => dig(text($m::claude_native_file(flag(w[1]), &unhex(w[2]))).as_bytes()),
            "A" => dig(text($m::app_data_npm_bin(flag(w[1]), &unhex(w[2]))).as_bytes()),
            "W" => dig(text($m::winget_links_dir(flag(w[1]), &unhex(w[2]))).as_bytes()),
            "X" => list(&$m::codex_native_candidates(flag(w[1]), &unhex(w[2]), flag(w[3]), w[4].parse().unwrap())),
            "S" => {
                let (h, a, l) = (unhex(w[2]), unhex(w[3]), unhex(w[4]));
                let s = match w[1] {
                    "0" => text($m::sample_claude_official(&h, &a, &l)),
                    "1" => text($m::sample_claude_native(&h, &a, &l)),
                    "2" => text($m::sample_npm_bin(&h, &a, &l)),
                    "3" => text($m::sample_winget(&h, &a, &l)),
                    "4" => text($m::sample_codex_native(&h, &a, &l)),
                    _ => text($m::sample_grok_official(&h, &a, &l)),
                };
                dig(s.as_bytes())
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// A PATH of `n` folders (Unix-like, some repeated), `extra` folders half of which are already on it, and the darwin
// common folders of a home.
fn path_input(n: usize, extra: usize) -> (String, Vec<String>, Vec<String>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut folders = Vec::with_capacity(n);
    for k in 0..n {
        let r = xs(&mut s);
        folders.push(match r % 4 {
            0 => format!("/usr/local/opt/pkg{k}/bin"),
            1 => format!("/Users/me/.cache/tool-{}/bin", r % 997),
            2 => format!("/opt/homebrew/Cellar/node/{}/bin", k % 50),
            _ => format!("/home/user/.local/share/폴더{k}/bin"),
        });
    }
    let current = folders.join(":");
    let mut ex = Vec::with_capacity(extra);
    for k in 0..extra {
        let r = xs(&mut s);
        ex.push(if r % 2 == 0 { folders[(r as usize >> 8) % n].clone() } else { format!("/new/engine{k}/bin") });
    }
    let prepend = vec!["/login/shell/bin".to_string(), String::new(), "/opt/homebrew/bin".to_string()];
    (current, ex, prepend)
}

// `n` package roots of mixed shape (posix, drive, UNC, relative, with '..' and '.').
fn roots(n: usize) -> Vec<String> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|k| {
        let r = xs(&mut s);
        match r % 5 {
            0 => format!("/opt/homebrew/lib/node_modules/@openai/codex{k}"),
            1 => format!("C:\\Users\\me{k}\\AppData\\Roaming\\npm\\node_modules\\@openai\\codex"),
            2 => format!("\\\\server\\share\\npm{k}\\..\\node_modules\\@openai\\codex\\"),
            3 => format!("lib/./node_modules/@openai/codex{k}/"),
            _ => format!("/home/u/.npm-global/lib/node_modules/@openai/../@openai/codex{}", r % 100),
        }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $cur:expr, $extra:expr, $prepend:expr, $common:expr, $roots:expr, $tag:literal) => {{
        let (cur, extra, prepend, common, roots): (&'static String, &'static Vec<String>, &'static Vec<String>,
            &'static Vec<String>, &'static Vec<String>) = ($cur, $extra, $prepend, $common, $roots);
        let mut v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("path_{}", $tag), Box::new(move || {
                match $m::path_with_folders(black_box(cur), ":", true, "/guard/bin", prepend, extra, common) {
                    None => 0,
                    Some(p) => text(p).len() as u64,
                }
            })),
        ];
        for (style, win32, platform, arm) in [("posix_darwin_arm", false, 0i64, true), ("posix_linux_x64", false, 1, false),
                                               ("win32_x64", true, 2, false), ("win32_arm", true, 2, true)] {
            v.push((format!("codex_{}_{}", style, $tag), Box::new(move || {
                let mut sum = 0u64;
                for r in roots.iter() {
                    let all = $m::codex_native_candidates(win32, black_box(r), arm, platform);
                    sum += all.len() as u64 + all.iter().map(|x| x.len() as u64).sum::<u64>();
                }
                sum
            })));
        }
        v
    }};
}

fn perf(rounds: usize, folders: usize, extra: usize, nroots: usize) {
    let (c, e, p) = path_input(folders, extra);
    let cur: &'static String = Box::leak(Box::new(c));
    let extra_v: &'static Vec<String> = Box::leak(Box::new(e));
    let prepend: &'static Vec<String> = Box::leak(Box::new(p));
    let common: &'static Vec<String> = Box::leak(Box::new(hand::common_bin_folders("/Users/me", 0)));
    let rs: &'static Vec<String> = Box::leak(Box::new(roots(nroots)));
    let mut all = Vec::new();
    // alternate the lanes: hand, pruv, hand, pruv per cell
    let h = lanes!(hand, cur, extra_v, prepend, common, rs, "hand");
    let s = lanes!(sol, cur, extra_v, prepend, common, rs, "pruv");
    for (a, b) in h.into_iter().zip(s.into_iter()) { all.push(a); all.push(b); }
    for (name, f) in all.iter() {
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
        let n = if name.starts_with("path") { format!("{folders}f+{extra}x") } else { format!("{nroots}r") };
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}", median(times));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case!(hand, line), case!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <folders> <extra> <roots>"),
    }
}
