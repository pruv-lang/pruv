#![allow(dead_code, unused_imports)]
// LMAP-EB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on the smoke
// cells (target_names M 1,000 / L 100,000 calls over 12 names with repeats, board_names L 10,000 calls over 20 ids).
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. `host!` is the host of README "Entries": it
// calls the probes (answers from the case line) in the TS order and the module's fns between them.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { if s.is_empty() { "-".into() } else { s.bytes().map(|b| format!("{b:02x}")).collect() } }
fn hexes(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",") } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
    fn map(&mut self) -> HashMap<String, String> { let k = self.texts(); let v = self.texts(); k.into_iter().zip(v).collect() }
}

// one case: the args as the host read them (text, "" for a non-string, plus the flags the TS branches on) and the
// probe answers (README "Entries")
struct C {
    name: String, id_kind: i64, id: String, body_is_str: bool, body: String, project_is_str: bool, project_id: String,
    rows_is_arr: bool, row_ids: Vec<String>, run_id: String, session_id: String, to: String, key: String,
    server_is_obj: bool, server_id: String, ids_is_arr: bool, ids: Vec<String>, choices_is_arr: bool,
    choice_keys: Vec<String>, package_id: String, direction: i64, board_id: String, from_board_id: String,
    to_board_id: String, card_id: String, card_ids_is_arr: bool, card_ids: Vec<String>,
    note: HashMap<String, String>, store_title: String, sched: HashMap<String, String>,
    proj: HashMap<String, (String, String)>, work: Vec<String>, undo: Vec<String>, sess: HashMap<String, String>,
    mcp: HashMap<String, String>, pane: HashMap<String, String>, pkg: Vec<String>, cards: Vec<String>,
    boards: HashMap<String, String>,
}
fn parse(line: &str) -> C {
    let mut t = Toks { t: line.split(' ').collect(), k: 0 };
    C {
        name: t.text(), id_kind: t.int(), id: t.text(), body_is_str: t.flag(), body: t.text(), project_is_str: t.flag(),
        project_id: t.text(), rows_is_arr: t.flag(), row_ids: t.texts(), run_id: t.text(), session_id: t.text(),
        to: t.text(), key: t.text(), server_is_obj: t.flag(), server_id: t.text(), ids_is_arr: t.flag(), ids: t.texts(),
        choices_is_arr: t.flag(), choice_keys: t.texts(), package_id: t.text(), direction: t.int(), board_id: t.text(),
        from_board_id: t.text(), to_board_id: t.text(), card_id: t.text(), card_ids_is_arr: t.flag(),
        card_ids: t.texts(), note: t.map(), store_title: t.text(), sched: t.map(),
        proj: { let k = t.texts(); let n = t.texts(); let p = t.texts(); k.into_iter().zip(n.into_iter().zip(p)).collect() },
        work: t.texts(), undo: t.texts(), sess: t.map(), mcp: t.map(), pane: t.map(), pkg: t.texts(), cards: t.texts(),
        boards: t.map(),
    }
}

fn capped(v: &[String], max: i64) -> &[String] { &v[..v.len().min(max as usize)] }

// actionTargetNames on one lane: `<names as hex list>|<probe log>` (judge.mjs prints the same)
macro_rules! host {
    ($m:ident, $c:expr) => {{
        let c: &C = $c;
        let kind = $m::action_kind(&c.name);
        let mut names: Vec<String> = Vec::new();
        let mut log: Vec<String> = Vec::new();
        match kind {
            1 | 2 => {
                if $m::text(&c.id) {
                    log.push(format!("N:{}", hex(&c.id)));
                    names.push(c.note.get(&c.id).cloned().unwrap_or_default());
                } else if kind == 1 && c.id_kind == 2 && c.body_is_str {
                    log.push(format!("T:{}", hex(&c.body)));
                    names.push(c.store_title.clone());
                }
            }
            3 => if $m::text(&c.id) {
                log.push(format!("S:{}", hex(&c.id)));
                names.push(c.sched.get(&c.id).cloned().unwrap_or_default());
            },
            4 => if c.project_is_str {
                log.push(format!("P:{}", hex(&c.project_id)));
                if let Some((n, p)) = c.proj.get(&c.project_id) { names.push($m::project_label(n, p)); }
            },
            5 => if $m::text(&c.id) && c.rows_is_arr {
                let rows: Vec<String> = c.row_ids.iter().filter(|r| $m::text(r)).cloned().collect();
                log.push(format!("W:{}:{}", hex(&c.id), hexes(&rows)));
                names.extend_from_slice(capped(&c.work, $m::work_folders_max()));
            },
            6 => if $m::text(&c.run_id) {
                log.push(format!("U:{}", hex(&c.run_id)));
                names.extend_from_slice(capped(&c.undo, $m::work_folders_max()));
            },
            7 => {
                if $m::text(&c.session_id) {
                    log.push(format!("E:{}", hex(&c.session_id)));
                    names.push(c.sess.get(&c.session_id).cloned().unwrap_or_default());
                }
                if $m::text(&c.to) { names.push($m::engine_label($m::engine_code(&c.to), &c.to)); }
            }
            8 | 9 | 10 => {
                let server: &str = if kind == 8 {
                    if $m::text(&c.id) { &c.id } else { "" }
                } else if kind == 9 {
                    if $m::text(&c.key) { &c.key[..$m::secret_server(&c.key) as usize] } else { "" }
                } else if c.server_is_obj && $m::text(&c.server_id) { &c.server_id } else { "" };
                if !server.is_empty() {
                    log.push(format!("M:{}", hex(server)));
                    names.push(c.mcp.get(server).cloned().unwrap_or_else(|| server.to_string()));
                }
            }
            11 | 12 => {
                let ids: Vec<&str> = if c.ids_is_arr { c.ids.iter().map(|s| s.as_str()).collect() }
                    else if c.choices_is_arr {
                        c.choice_keys.iter().filter(|k| $m::text(k) && $m::pane_set_id(k) >= 0)
                            .map(|k| &k[$m::pane_set_id(k) as usize..]).collect()
                    } else { vec![] };
                if kind == 12 && ids.is_empty() && $m::text(&c.package_id) && (c.direction == 1 || c.direction == 2) {
                    log.push(format!("K:{}:{}", hex(&c.package_id), if c.direction == 1 { "out" } else { "in" }));
                    names.extend_from_slice(capped(&c.pkg, $m::card_ids_max()));
                } else if c.direction == 1 {
                    for id in &ids[..ids.len().min($m::card_ids_max() as usize)] {
                        if $m::text(id) {
                            log.push(format!("Q:{}", hex(id)));
                            names.push(c.pane.get(*id).cloned().unwrap_or_default());
                        }
                    }
                }
            }
            13 | 14 | 15 => {
                let mut card_ids: Vec<String> = Vec::new();
                if kind == 14 && $m::text(&c.card_id) { card_ids.push(c.card_id.clone()); }
                if kind == 15 && c.card_ids_is_arr {
                    for id in capped(&c.card_ids, $m::card_ids_max()) { if $m::text(id) { card_ids.push(id.clone()); } }
                }
                let mut cards: Vec<String> = Vec::new();
                if !card_ids.is_empty() {
                    log.push(format!("C:{}", hexes(&card_ids)));
                    cards = c.cards.clone();
                }
                let ids = $m::board_ids(&c.board_id, &c.from_board_id, &c.to_board_id, &cards);
                if !ids.is_empty() {
                    log.push(format!("B:{}", hexes(&ids)));
                    names.extend($m::board_names(&ids, &c.boards));
                }
            }
            _ => {}
        }
        format!("{}|{}", hexes(&$m::target_names(&names)), log.join(";"))
    }};
}

// ---------------------------------------------------------------- perf (smoke)
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf_names() -> Vec<String> {
    ["  Codex ", "메모 제목", "Board A", "Codex", "\tproj — /home/a/p\n", "", "Board A", "  ", "Claude", "보드 B ",
     "메모 제목", "work/folder/x"].iter().map(|s| s.to_string()).collect()
}
fn perf_board() -> (Vec<String>, HashMap<String, String>) {
    let ids: Vec<String> = (0..20).map(|i| format!("board-{i:02}-{}", "x".repeat(i % 5))).collect();
    let found = ids.iter().enumerate().filter(|(i, _)| i % 4 != 3).map(|(i, id)| (id.clone(), format!("보드 이름 {i}"))).collect();
    (ids, found)
}

macro_rules! lanes {
    ($m:ident, $tag:literal) => {{
        let names: &'static Vec<String> = Box::leak(Box::new(perf_names()));
        let (ids, found) = perf_board();
        let ids: &'static Vec<String> = Box::leak(Box::new(ids));
        let found: &'static HashMap<String, String> = Box::leak(Box::new(found));
        let v: Vec<(String, &'static str, Box<dyn Fn(usize) -> u64>)> = vec![
            (format!("target_names_{}", $tag), "M,L", Box::new(move |calls: usize| {
                let mut sum = 0u64;
                for _ in 0..calls {
                    let r = $m::target_names(black_box(names));
                    sum += r.len() as u64 + r.iter().map(|s| s.len() as u64).sum::<u64>();
                }
                sum
            })),
            (format!("board_names_{}", $tag), "L", Box::new(move |calls: usize| {
                let mut sum = 0u64;
                for _ in 0..calls {
                    let r = $m::board_names(black_box(ids), black_box(found));
                    sum += r.len() as u64 + r.iter().map(|s| s.len() as u64).sum::<u64>();
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    // hand and Pruv alternate per lane
    let all: Vec<_> = lanes!(hand, "hand").into_iter().zip(lanes!(sol, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, cells, f) in all.iter() {
        for cell in cells.split(',') {
            let calls = match (name.starts_with("target"), cell) { (true, "M") => 1_000, (true, _) => 100_000, _ => 10_000 };
            black_box(f(calls));
            let mut times = Vec::new();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let mut sum = 0;
            for _ in 0..rounds {
                let t = Instant::now();
                sum = black_box(f(calls));
                times.push(t.elapsed().as_nanos());
            }
            let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
            let m = median(times);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
                m as f64 / calls as f64);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let c = parse(line);
                println!("{}\t{}", host!(hand, &c), host!(sol, &c));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
