#![allow(dead_code, unused_imports)]
// LMAP-BA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <size>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. On rs/llvm a `Vec<i64>` / `Vec<bool>` / `String`
// result is a `PruvOwned<_>`, so run.py fills the OUTIMPL slot with the llvm impls of the plain-value traits below.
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

// The list and text results on a lane, as plain values.
trait Ints { fn ints(self) -> Vec<i64>; }
impl Ints for Vec<i64> { fn ints(self) -> Vec<i64> { self } }
trait Bools { fn bools(self) -> Vec<bool>; }
impl Bools for Vec<bool> { fn bools(self) -> Vec<bool> { self } }
trait Text { fn text(self) -> String; }
impl Text for String { fn text(self) -> String { self } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn opt(has: bool, v: i64) -> String { if has { v.to_string() } else { "-".to_string() } }

// GpuSample rows from the per-field entries: `<name hex>|<busy>|<used>|<total>` joined by `;`
fn rows(names: Vec<String>, bh: Vec<bool>, b: Vec<i64>, uh: Vec<bool>, u: Vec<i64>, th: Vec<bool>, t: Vec<i64>) -> String {
    let n = names.len();
    assert!(bh.len() == n && b.len() == n && uh.len() == n && u.len() == n && th.len() == n && t.len() == n);
    (0..n).map(|k| format!("{}|{}|{}|{}", hex(&names[k]), opt(bh[k], b[k]), opt(uh[k], u[k]), opt(th[k], t[k])))
        .collect::<Vec<_>>().join(";")
}

// The fixed keys judge.mjs reads UNIT with (0 when not an own key).
const UNIT_KEYS: [&str; 12] = ["", "B", "KiB", "MiB", "GiB", "b", "kib", "KB", "TiB", "constructor", "toString", "__proto__"];

// One case on one lane, `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = $line.split(' ');
        match t.next().unwrap() {
            "G" => {
                let s = unhex(t.next().unwrap());
                rows($m::nvidia_gpu_names(&s), $m::nvidia_gpu_busy_has(&s).bools(), $m::nvidia_gpu_busy(&s).ints(),
                    $m::nvidia_gpu_used_has(&s).bools(), $m::nvidia_gpu_used(&s).ints(),
                    $m::nvidia_gpu_total_has(&s).bools(), $m::nvidia_gpu_total(&s).ints())
            }
            "I" => {
                let s = unhex(t.next().unwrap());
                let names = $m::ioreg_names(&s);
                let n = names.len();
                rows(names, $m::ioreg_busy_has(&s).bools(), $m::ioreg_busy(&s).ints(),
                    $m::ioreg_used_has(&s).bools(), $m::ioreg_used(&s).ints(), vec![false; n], vec![0; n])
            }
            "A" => {
                let s = unhex(t.next().unwrap());
                let (p, nm) = ($m::nvidia_app_pids(&s).ints(), $m::nvidia_app_names(&s));
                let (mh, m) = ($m::nvidia_app_memory_has(&s).bools(), $m::nvidia_app_memory(&s).ints());
                assert!(nm.len() == p.len() && mh.len() == p.len() && m.len() == p.len());
                (0..p.len()).map(|k| format!("{}|{}|{}", p[k], hex(&nm[k]), opt(mh[k], m[k]))).collect::<Vec<_>>().join(";")
            }
            "F" => {
                let s = unhex(t.next().unwrap());
                if $m::fdinfo_has(&s) { format!("{}|{}", hex(&$m::fdinfo_key(&s).text()), $m::fdinfo_vram(&s)) } else { "-".to_string() }
            }
            "X" => hex(&$m::xml_text(&unhex(t.next().unwrap())).text()),
            "M" => { let s = unhex(t.next().unwrap()); opt($m::mib_has(&s), $m::mib_value(&s)) }
            "S" => {
                let has = t.next().unwrap() != "0";
                let s = unhex(t.next().unwrap());
                opt($m::size_of_has(has, &s), $m::size_of_value(has, &s))
            }
            "P" => $m::clamp_percent(t.next().unwrap().parse().unwrap()).to_string(),
            "C" => {
                let mut v = vec![$m::mib_size()];
                v.extend(UNIT_KEYS.iter().map(|k| $m::unit_bytes(k)));
                v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// nvidia-smi csv: `lines` GPU rows, some names with commas, one in five with [N/A] memory.
fn gpu_csv(lines: usize) -> String {
    let mut s = String::new();
    for k in 0..lines {
        let name = if k % 3 == 0 { "NVIDIA GeForce RTX 4090, Founders" } else { "NVIDIA RTX A6000" };
        let used = if k % 5 == 4 { "[N/A]".to_string() } else { format!("{}", (k * 37) % 24000) };
        s.push_str(&format!("{name}, {}, {used}, 24564\n", (k * 13) % 101));
    }
    s
}
// nvidia-smi -q -x: `blocks` <process_info> blocks, pids repeating every 97 so some add up, entities in names.
fn apps_xml(blocks: usize) -> String {
    let mut s = String::from("<?xml version=\"1.0\" ?>\n<nvidia_smi_log>\n<gpu id=\"00000000:01:00.0\">\n<processes>\n");
    for k in 0..blocks {
        let mem = if k % 11 == 10 { "N/A".to_string() } else { format!("{} MiB", (k * 53) % 8192) };
        s.push_str(&format!("<process_info>\n<gpu_instance_id>N/A</gpu_instance_id>\n<compute_instance_id>N/A</compute_instance_id>\n\
<pid>{}</pid>\n<type>C+G</type>\n<process_name>C:\\Program Files\\App &amp; Co\\bin\\app{}.exe</process_name>\n\
<used_memory>{mem}</used_memory>\n</process_info>\n", 1000 + k % 97, k % 7));
    }
    s.push_str("</processes>\n</gpu>\n</nvidia_smi_log>\n");
    s
}
// /proc/<pid>/fdinfo/<fd> of an amdgpu client, padded with engine lines to `bytes`.
fn fdinfo(bytes: usize) -> String {
    let mut s = String::from("pos:\t0\nflags:\t02100002\nmnt_id:\t26\nino:\t1056\ndrm-driver:\tamdgpu\ndrm-client-id:\t1234\ndrm-pdev:\t0000:03:00.0\n");
    let mut k = 0;
    while s.len() < bytes {
        s.push_str(&format!("drm-engine-gfx{k}:\t{} ns\ndrm-memory-gtt:\t{} KiB\n", k * 7919, k * 4));
        k += 1;
    }
    s.push_str("drm-memory-vram:\t65536 KiB\ndrm-resident-vram:\t131072 KiB\n");
    s
}
// ioreg -r -d 1 -c IOAccelerator: accelerator blocks with PerformanceStatistics up to `bytes`.
fn ioreg(bytes: usize) -> String {
    let mut s = String::new();
    let mut k = 0;
    while s.len() < bytes {
        s.push_str(&format!("+-o AGXAcceleratorG14X  <class AGXAcceleratorG14X, id 0x10000{k:04x}, registered, matched, active, busy 0 (0 ms), retain 50>\n\
  {{\n    \"IOClass\" = \"AGXAcceleratorG14X\"\n    \"model\" = \"Apple M2 Max\"\n    \"gpu-core-count\" = 38\n\
    \"PerformanceStatistics\" = {{\"In use system memory (driver)\"=0,\"Alloc system memory\"=1342177280,\"Tiler Utilization %\"=3,\
\"Renderer Utilization %\"=4,\"Device Utilization %\"={},\"In use system memory\"={}}}\n  }}\n  \n", k % 100, 268435456 + k));
        k += 1;
    }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $cell:expr, $txt:expr, $reps:expr) => {{
        let txt: &'static str = $txt;
        let reps: usize = $reps;
        let f: Box<dyn Fn() -> u64> = match $cell {
            "gpus" => Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let s = black_box(txt);
                    let n = $m::nvidia_gpu_names(s);
                    let b = $m::nvidia_gpu_busy(s).ints();
                    let u = $m::nvidia_gpu_used(s).ints();
                    let uh = $m::nvidia_gpu_used_has(s).bools();
                    sum += n.len() as u64 + b.iter().sum::<i64>() as u64 + u.last().copied().unwrap_or(0) as u64 + uh.len() as u64;
                }
                sum
            }),
            "apps" => Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let s = black_box(txt);
                    let p = $m::nvidia_app_pids(s).ints();
                    let n = $m::nvidia_app_names(s);
                    let m = $m::nvidia_app_memory(s).ints();
                    sum += p.len() as u64 + n.iter().map(|x| x.len() as u64).sum::<u64>() + m.iter().sum::<i64>() as u64;
                }
                sum
            }),
            "fdinfo" => Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let s = black_box(txt);
                    if $m::fdinfo_has(s) { sum += $m::fdinfo_key(s).text().len() as u64 + $m::fdinfo_vram(s) as u64; }
                }
                sum
            }),
            "ioreg" => Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    let s = black_box(txt);
                    let n = $m::ioreg_names(s);
                    let b = $m::ioreg_busy(s).ints();
                    let u = $m::ioreg_used(s).ints();
                    sum += n.len() as u64 + b.iter().sum::<i64>() as u64 + u.last().copied().unwrap_or(0) as u64;
                }
                sum
            }),
            c => panic!("bad cell {c}"),
        };
        f
    }};
}

fn perf(rounds: usize, cell: &str, size: usize) {
    let txt: &'static str = Box::leak(match cell {
        "gpus" => gpu_csv(size),
        "apps" => apps_xml(size),
        "fdinfo" => fdinfo(size),
        "ioreg" => ioreg(size),
        c => panic!("bad cell {c}"),
    }.into_boxed_str());
    // repeat the small cells so one round is about as long as a large one
    let reps = (4_194_304 / txt.len()).max(1);
    let all: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![("hand", lane!(hand, cell, txt, reps)), ("pruv", lane!(sol, cell, txt, reps))];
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
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"cell\":\"{cell}/{size}\",\"bytes\":{},\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{reps},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            txt.len(), m as f64 / reps as f64);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <size>"),
    }
}
