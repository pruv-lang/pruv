#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FF harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/xferskills.rs. A Pruv `String` result is a std String on
// rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait; Vec<i64> results through `Ints` (run.py fills
// the OUTIMPL slot below with the llvm impls).
// The host steps (the content hash compare, the joins and the occupied paths, the registry answers, plainFileName,
// NFC / NFKD from run.py) run here on the case's world, the same world judge.mjs gives the TS; the decisions are the
// module's.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@/xferskills.rs"] mod hd;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
// Vec<i64> arguments: a Vec<i64> for the hand Rust and rs/rust, a PruvOwned<i64> on rs/llvm (`&ints_in(&v)`).
trait FromInts { fn from_ints(v: &[i64]) -> Self; }
impl FromInts for Vec<i64> { fn from_ints(v: &[i64]) -> Self { v.to_vec() } }
fn ints_in<T: FromInts>(v: &[i64]) -> T { T::from_ints(v) }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }
fn s_of<T: Bytes>(t: &T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the judge prints it: hex up to 64 bytes ('-' for none), else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}
fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn num_list(h: &str) -> Vec<i64> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| k.parse().unwrap()).collect()
}
fn flag(w: &str) -> bool { w == "1" }

// schema.ts plainFileName (host): 1..255 UTF-16 units, not '.' / '..', none of <>:"|?*\/ or a control below 0x20, no
// trailing '.' or ' ', not a reserved device name (ASCII case-insensitive) alone or before a '.'.
fn plain(name: &str) -> bool {
    let units = name.encode_utf16().count();
    if units == 0 || units > 255 || name == "." || name == ".." { return false; }
    if name.bytes().any(|b| b < 0x20 || b"<>:\"|?*\\/".contains(&b)) { return false; }
    if name.ends_with('.') || name.ends_with(' ') { return false; }
    let l = name.to_ascii_lowercase();
    let head = l.split('.').next().unwrap();
    let dev = matches!(head, "con" | "prn" | "aux" | "nul")
        || (head.len() == 4 && (head.starts_with("com") || head.starts_with("lpt")) && (b'1'..=b'9').contains(&head.as_bytes()[3]));
    !dev
}

// The host's join for a location code (judge.mjs: project k at /proj<k>, homes /hc and /hx, account homes acc[k];
// posix.join drops a trailing '/' of the home).
fn loc_path(code: i64, project: i64, acc: &[String], name: &str) -> String {
    match code {
        1 => format!("/proj{project}/.claude/skills/{name}"),
        2 => format!("/proj{project}/.agents/skills/{name}"),
        3 => format!("/hc/skills/{name}"),
        4 => format!("/hx/.agents/skills/{name}"),
        k => format!("{}/skills/{name}", acc[(k - 5) as usize].trim_end_matches('/')),
    }
}

// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// F <rel>                                                       secretFile: 1 / 0
// H <es> <ep> <ek> <eb> <eo> <bn> <bb> <bh>                     skillContentHash: dig(joined text)
// S <folders> <es> <ep> <nf> <ek> <eb> <eo> <xs> <xp> <bn> <bb> <bh> <hash>      validateSkills: ok / bad
// P <folders> <names> <pname> <hash> <es> <ep> <ek> <eb> <pn> <en> <acc> <acct> <op> <od> <om> <oh> <rs> <rn> <rt>
//   <list> <ck> <win>                                           planSkills: items by ',' (judge.mjs plan)
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "F" => if $m::secret_file(&unhex(w[1])) { "1".to_string() } else { "0".to_string() },
            "H" => {
                let (ep, ek, eb, eo) = (hex_list(w[2]), num_list(w[3]), num_list(w[4]), hex_list(w[5]));
                let (bn, bh) = (hex_list(w[6]), hex_list(w[8]));
                let bi = $m::blob_index(&eo, &bn);
                let shas: Vec<String> = bi.ints().iter().map(|&k| if k >= 0 { bh[k as usize].clone() } else { String::new() }).collect();
                dig(text($m::hash_text(&ints_in(&ek), &ep, &ints_in(&eb), &shas)).as_bytes())
            }
            "S" => {
                let folders = hex_list(w[1]);
                let (es, ep, nf, ek, eb, eo) = (num_list(w[2]), hex_list(w[3]), hex_list(w[4]), num_list(w[5]), num_list(w[6]), hex_list(w[7]));
                let (xs, xp) = (num_list(w[8]), hex_list(w[9]));
                let (bn, bb, bh, hash) = (hex_list(w[10]), num_list(w[11]), hex_list(w[12]), hex_list(w[13]));
                // the host's contentHash answer per skill (sha256 is host; the judge's digest is the joined text)
                let bi = $m::blob_index(&eo, &bn);
                let bi = bi.ints();
                let hash_ok: Vec<i64> = (0..folders.len()).map(|s| {
                    let at: Vec<usize> = (0..es.len()).filter(|&e| es[e] == s as i64).collect();
                    let k: Vec<i64> = at.iter().map(|&e| ek[e]).collect();
                    let p: Vec<String> = at.iter().map(|&e| ep[e].clone()).collect();
                    let b: Vec<i64> = at.iter().map(|&e| eb[e]).collect();
                    let sh: Vec<String> = at.iter().map(|&e| if bi[e] >= 0 { bh[bi[e] as usize].clone() } else { String::new() }).collect();
                    (text($m::hash_text(&ints_in(&k), &p, &ints_in(&b), &sh)) == hash[s]) as i64
                }).collect();
                let r = $m::skills_problem(&folders, &ints_in(&es), &ep, &nf, &ints_in(&ek), &ints_in(&eb), &eo, &ints_in(&xs),
                                           &xp, &bn, &ints_in(&bb), &ints_in(&hash_ok));
                if r == 0 { "ok".to_string() } else { "bad".to_string() }
            }
            "P" => {
                let (folders, names, pname, hashes) = (hex_list(w[1]), hex_list(w[2]), hex_list(w[3]), hex_list(w[4]));
                let (es, ep, eb) = (num_list(w[5]), hex_list(w[6]), num_list(w[8]));
                let (pn, en, acc, acct) = (hex_list(w[9]), num_list(w[10]), hex_list(w[11]), flag(w[12]));
                let (op, od, om, oh) = (hex_list(w[13]), num_list(w[14]), num_list(w[15]), hex_list(w[16]));
                let (rs, rn, rt) = (num_list(w[17]), hex_list(w[18]), num_list(w[19]));
                let (has_list, ck, win) = (flag(w[20]), unhex(w[21]), flag(w[22]));
                let world: HashMap<&str, (i64, i64, &str)> =
                    (0..op.len()).map(|i| (op[i].as_str(), (od[i], om[i], oh[i].as_str()))).collect();
                let n_acc = if acct { acc.len() as i64 } else { 0 };
                let n = folders.len();
                // the registry answer for one name (judge.mjs lairCustomSkillsList; a throwing scope answers false)
                let recorded = |name: &str, p: i64| -> bool {
                    let q = $m::name_queries(has_list, p, pn.len() as i64);
                    let q = q.ints();
                    let answers: Vec<i64> = (0..q.len() / 2).map(|j| {
                        let (scope, g) = (q[2 * j], q[2 * j + 1] != 0);
                        if rt.contains(&scope) { return 0; }
                        (0..rn.len()).any(|i| rn[i] == name && (rs[i] == scope || (g && rs[i] == -1))) as i64
                    }).collect();
                    $m::registered(&ints_in(&answers))
                };
                let mut proj = Vec::new();
                let mut locs: Vec<Vec<i64>> = Vec::new();
                let (mut n_existing, mut rec, mut all_equal, mut stamp) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for s in 0..n {
                    let p = $m::project_of(&pname[s], &pn);
                    let l = $m::location_kinds(&ints_in(&en), p >= 0, n_acc).ints().to_vec();
                    let existing: Vec<String> = l.iter().map(|&c| loc_path(c, p, &acc, &folders[s]))
                        .filter(|x| world.contains_key(x.as_str())).collect();
                    n_existing.push(existing.len() as i64);
                    all_equal.push(existing.iter().all(|x| { let v = world[x.as_str()]; v.0 == 1 && v.2 == hashes[s] }) as i64);
                    stamp.push(existing.first().map(|x| world[x.as_str()].1).unwrap_or(0));
                    rec.push(recorded(&folders[s], p) as i64);
                    proj.push(p);
                    locs.push(l);
                }
                let folder_plain: Vec<i64> = folders.iter().map(|f| plain(f) as i64).collect();
                let entry_plain: Vec<i64> = ep.iter().map(|x| x.split('/').all(plain) as i64).collect();
                let st = $m::plan_states(en.len() as i64, win, &ints_in(&folder_plain), &ints_in(&es), &ints_in(&entry_plain),
                                         &ints_in(&n_existing), &ints_in(&rec), &ints_in(&all_equal));
                let states = st.ints().to_vec();
                // the names the host reports taken (occupied at a location or recorded) per same-name skill
                let mut universe: Vec<String> = rn.clone();
                universe.extend(op.iter().map(|x| x.rsplit('/').next().unwrap().to_string()));
                universe.sort();
                universe.dedup();
                let (mut taken_skill, mut taken_names) = (Vec::new(), Vec::new());
                for s in 0..n {
                    if states[s] != 2 { continue; }
                    for u in &universe {
                        if locs[s].iter().any(|&c| world.contains_key(loc_path(c, proj[s], &acc, u).as_str())) || recorded(u, proj[s]) {
                            taken_skill.push(s as i64);
                            taken_names.push(u.clone());
                        }
                    }
                }
                let out = $m::plan_names(&folders, &ints_in(&states), &ck, &ints_in(&taken_skill), &taken_names);
                let out: Vec<String> = out.iter().map(|x| s_of(x)).collect();
                let bv = $m::skill_bytes(n as i64, &ints_in(&es), &ints_in(&eb));
                let bytes = bv.ints();
                let items: Vec<String> = (0..n).map(|s| {
                    let (word, blocked) = match states[s] { 0 => ("new", "-"), 1 => ("identical", "-"), 2 => ("same-name", "-"),
                                                             3 => ("blocked", "no-engine"), _ => ("blocked", "bad-name") };
                    let title = text($m::skill_title(&names[s], &folders[s]));
                    let copy = if states[s] == 2 { out[s].clone() } else { folders[s].clone() };
                    let at = if states[s] == 1 || states[s] == 2 { stamp[s].to_string() } else { "-".to_string() };
                    let pid = if proj[s] >= 0 { format!("id{}", proj[s]) } else { "-".to_string() };
                    format!("{word}:{blocked}:{}:{pid}:{}:{}:{}:{at}", dig(out[s].as_bytes()), dig(title.as_bytes()), bytes[s],
                            dig(copy.as_bytes()))
                }).collect();
                if items.is_empty() { "-".to_string() } else { items.join(",") }
            }
            c => panic!("bad case {c}"),
        }
    }};
}

// Perf cells (brief): skills_problem L 100 skills x 1,000 entries (100 calls of one valid skill each: SKILLS_MAX is
// 64, so one batch of 100 stops at the count check); hash_order M 10,000 paths; secret_file L 100,000 paths.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }
fn word(r: u64, len: u64) -> String { (0..len).map(|i| (b'a' + ((r >> (i % 20 * 3)) % 26) as u8) as char).collect() }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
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
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
        m as f64 / n as f64);
}

macro_rules! lanes {
    ($name:expr, $n:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        { use hd as $m; time(&format!("{}_hand", $name), $n, $rounds, &|| $body); }
        { use sol as $m; time(&format!("{}_pruv", $name), $n, $rounds, &|| $body); }
    }};
}

// One valid skill of `n` entries: SKILL.md, 10 dirs, files d<k>/f<j>.txt with one blob each.
struct Skill { folders: Vec<String>, es: Vec<i64>, ep: Vec<String>, ek: Vec<i64>, eb: Vec<i64>, eo: Vec<String>,
               bn: Vec<String>, bb: Vec<i64> }
fn perf_skill(next: &mut impl FnMut() -> u64, n: usize) -> Skill {
    let mut k = Skill { folders: vec![word(next(), 8)], es: vec![], ep: vec![], ek: vec![], eb: vec![], eo: vec![], bn: vec![], bb: vec![] };
    let mut file = |k: &mut Skill, path: String, size: i64| {
        let name = format!("s0f{}", k.bn.len());
        k.es.push(0); k.ep.push(path); k.ek.push(1); k.eb.push(size); k.eo.push(name.clone());
        k.bn.push(name); k.bb.push(size);
    };
    file(&mut k, "SKILL.md".into(), 100);
    for d in 0..10 { k.es.push(0); k.ep.push(format!("Dir{d}")); k.ek.push(0); k.eb.push(0); k.eo.push(String::new()); }
    let mut j = 0;
    while k.ep.len() < n {
        let r = next();
        file(&mut k, format!("Dir{}/{}-{j}.txt", r % 10, word(r, 4 + r % 9)), (r % 100_000) as i64);
        j += 1;
    }
    k
}

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "skills_problem" => {
            let n = 100;
            let skills: Vec<Skill> = (0..n).map(|_| perf_skill(&mut next, 1_000)).collect();
            let nf: Vec<Vec<String>> = skills.iter().map(|k| k.ep.clone()).collect();
            let none_s: Vec<String> = Vec::new();
            macro_rules! sp_lane {
                ($m:ident, $lane:expr) => {{
                    let ys: Vec<_> = skills.iter().map(|k| (ints_in(&k.es), ints_in(&k.ek), ints_in(&k.eb), ints_in(&k.bb),
                                                             ints_in(&[1]), ints_in(&[]))).collect();
                    time($lane, n, rounds, &|| skills.iter().zip(&ys).zip(&nf).map(|((k, y), f)|
                        $m::skills_problem(black_box(&k.folders), &y.0, &k.ep, f, &y.1, &y.2, &k.eo, &y.5, &none_s, &k.bn, &y.3,
                                           &y.4) as u64 + 1).sum());
                }};
            }
            sp_lane!(hd, "skills_problem_hand");
            sp_lane!(sol, "skills_problem_pruv");
        }
        "hash_order" => {
            let n = 10_000;
            let paths: Vec<String> = (0..n).map(|i| {
                let r = next();
                let mut p = format!("{}{}", word(r, 3 + r % 6), if r % 3 == 0 { "É" } else { "" });
                if r % 4 != 0 { p = format!("{}/{p}", word(r >> 7, 2 + r % 3)); }
                if r % 17 == 0 { p.push('😀'); }
                format!("{p}{}", i % 97)
            }).collect();
            lanes!("hash_order", n, rounds, |m| m::hash_order(black_box(&paths)).ints().iter().take(64).map(|&v| v as u64).sum());
        }
        "secret_file" => {
            let n = 100_000;
            let dirs = ["a", "src", ".codex", ".Claude", "x/y", "docs", "node_modules"];
            let names = [".env", "id_rsa", "notes.md", "auth.json", "readme.txt", "key.pem", "myToken.txt", "run.sh", "data.json"];
            let paths: Vec<String> = (0..n).map(|_| {
                let r = next();
                let mut p = String::new();
                for k in 0..(r % 4) { p.push_str(dirs[((r >> (8 + 3 * k)) % dirs.len() as u64) as usize]); p.push('/'); }
                p.push_str(&word(r >> 20, r % 5));
                p.push_str(names[((r >> 40) % names.len() as u64) as usize]);
                p
            }).collect();
            lanes!("secret_file", n, rounds, |m| paths.iter().map(|p| m::secret_file(black_box(p)) as u64).sum());
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hd, line));
                out.push('\t');
                out.push_str(&case!(sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
