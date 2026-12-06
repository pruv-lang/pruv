#![allow(dead_code)]
// cases <file> writes one hand<TAB>pruv line per case. perf <rounds> <cell> times both lanes.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@/chanwalk.rs"] mod hd;
use std::hint::black_box;
use std::time::Instant;

mod compiled {
    pub use super::sol::{entry_action, ext_is_code, file_text_hit, max_bytes, max_files, max_names,
        max_walk_up, mcp_pick_limit, plugin_id_ok, server_name_ok, word_picks};
    pub fn id_pick(ids: &Vec<String>, present: &Vec<i64>, arrays: &Vec<i64>, max: i64, have: i64) -> impl super::Ints {
        super::sol::id_pick(ids, @PRESENT@, @ARRAYS@, max, have)
    }
}

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let bytes = (0..t.len()).step_by(2)
        .map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn show_ints(xs: &[i64]) -> String {
    xs.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}
fn show_names(xs: &[String]) -> String {
    xs.iter().map(|s| s.bytes().map(|b| format!("{b:02x}")).collect::<String>())
        .collect::<Vec<_>>().join(",")
}
fn number<T: std::str::FromStr>(it: &mut std::str::SplitWhitespace<'_>) -> T {
    it.next().unwrap().parse().ok().unwrap()
}
fn flag(it: &mut std::str::SplitWhitespace<'_>) -> bool { number::<i64>(it) != 0 }
fn word(it: &mut std::str::SplitWhitespace<'_>) -> String { unhex(it.next().unwrap()) }
fn words(it: &mut std::str::SplitWhitespace<'_>) -> Vec<String> {
    (0..number::<usize>(it)).map(|_| word(it)).collect()
}

struct File { path: String, kind: char, size: i64, text: String }
struct Plugin { id: String, array: bool, paths: Vec<String> }
struct Server { name: String, command_ok: bool, words: Vec<String> }
struct World {
    project: String,
    files: Vec<File>,
    plugins: Vec<Plugin>,
    mcp: Vec<(String, Vec<Server>)>,
}
fn load_world(it: &mut std::str::SplitWhitespace<'_>) -> World {
    let project = word(it);
    let files = (0..number::<usize>(it)).map(|_| File {
        path: word(it), kind: number(it), size: number(it), text: word(it),
    }).collect();
    let plugins = (0..number::<usize>(it)).map(|_| Plugin {
        id: word(it), array: flag(it), paths: words(it),
    }).collect();
    let mcp = (0..number::<usize>(it)).map(|_| {
        let dir = word(it);
        let servers = (0..number::<usize>(it)).map(|_| Server {
            name: word(it), command_ok: flag(it), words: words(it),
        }).collect();
        (dir, servers)
    }).collect();
    World { project, files, plugins, mcp }
}
fn parent(path: &str) -> &str {
    match path.rsplit_once('/') { Some((p, _)) if !p.is_empty() => p, _ => "/" }
}
fn normalize(path: &str) -> String {
    let mut segments = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => (),
            ".." => { segments.pop(); }
            _ => segments.push(part),
        }
    }
    format!("/{}", segments.join("/"))
}
fn lookup<'a>(files: &'a [File], path: &str) -> Option<&'a File> {
    let key = normalize(path);
    files.iter().find(|f| f.path == key)
}
fn is_file(f: &File) -> bool { f.kind == 'f' || f.kind == 'x' }
fn declares(f: &File, max: i64, text_hit: impl Fn(i64, i64, &str) -> bool) -> bool {
    if f.kind != 'f' { return false; }
    let text = if f.size <= max { f.text.as_str() } else { "" };
    text_hit(f.size, max, text)
}

struct Walk {
    action: fn(bool, bool, i64, i64, bool) -> i64,
    code: fn(&str) -> bool,
    text_hit: fn(i64, i64, &str) -> bool,
    max_files: i64,
    max_bytes: i64,
}
impl Walk {
    fn visit(&self, files: &[File], directory: &str, depth: i64, seen: &mut i64) -> bool {
        for f in files.iter().filter(|f| f.path != directory && parent(&f.path) == directory) {
            if *seen >= self.max_files { return false; }
            let name = f.path.rsplit('/').next().unwrap();
            let kind = if name == "node_modules" { 1 } else if name.starts_with('.') { 2 } else { 0 };
            match (self.action)(f.kind == 'd', is_file(f), depth, kind, (self.code)(name)) {
                1 if self.visit(files, &f.path, depth + 1, seen) => return true,
                2 => {
                    *seen += 1;
                    if declares(f, self.max_bytes, self.text_hit) { return true; }
                }
                _ => (),
            }
        }
        false
    }
    fn folder(&self, files: &[File], path: &str) -> bool {
        lookup(files, path).is_some_and(|f| f.kind == 'd' && self.visit(files, &f.path, 0, &mut 0))
    }
    fn server_word(&self, files: &[File], path: &str) -> bool {
        lookup(files, path).is_some_and(|f| {
            if f.kind == 'd' { return self.visit(files, &f.path, 0, &mut 0); }
            is_file(f) && (self.code)(path) && declares(f, self.max_bytes, self.text_hit)
        })
    }
}
const OFFICIAL: [&str; 4] = [
    "telegram@claude-plugins-official", "discord@claude-plugins-official",
    "imessage@claude-plugins-official", "fakechat@claude-plugins-official",
];

macro_rules! world {
    ($m:ident, $input:expr) => {{
        let w = $input;
        let walk = Walk { action: $m::entry_action, code: $m::ext_is_code, text_hit: $m::file_text_hit,
            max_files: $m::max_files(), max_bytes: $m::max_bytes() };
        let cap = $m::max_names();
        let mut ids: Vec<String> = OFFICIAL.iter().map(|s| s.to_string()).collect();
        let mut rest = w.plugins.as_slice();
        while !rest.is_empty() && (ids.len() as i64) < cap {
            let labels: Vec<String> = rest.iter().map(|p| p.id.clone()).collect();
            let present: Vec<i64> = rest.iter().map(|p| ids.contains(&p.id) as i64).collect();
            let arrays: Vec<i64> = rest.iter().map(|p| p.array as i64).collect();
            let picked = $m::id_pick(&labels, &present, &arrays, cap, ids.len() as i64);
            let Some(&last) = picked.ints().last() else { break };
            for &i in picked.ints() {
                let p = &rest[i as usize];
                if p.paths.iter().any(|s| s.starts_with('/') && walk.folder(&w.files, s)) {
                    ids.push(p.id.clone());
                }
            }
            // Refill the candidate window after any failed declaration tests.
            rest = &rest[last as usize + 1..];
        }
        let mut names: Vec<String> = Vec::new();
        let start = normalize(&w.project);
        let mut dir = start.as_str();
        for _ in 0..$m::max_walk_up() {
            if let Some((_, list)) = w.mcp.iter().find(|(path, _)| path == dir) {
                for s in list.iter().take(cap as usize) {
                    if !$m::server_name_ok(&s.name) { continue; }
                    let picked = $m::word_picks(&s.words, s.command_ok, 1);
                    if picked.ints().iter().any(|&i| walk.server_word(&w.files, &s.words[i as usize]))
                        && !names.contains(&s.name)
                    {
                        names.push(s.name.clone());
                    }
                }
            }
            let next = parent(dir);
            if next == dir { break; }
            dir = next;
        }
        names.truncate(cap as usize);
        format!("{}|{}", show_names(&ids), show_names(&names))
    }};
}

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut it = $line.split_whitespace();
        match it.next().unwrap() {
            "P" => ($m::plugin_id_ok(&word(&mut it)) as i64).to_string(),
            "S" => ($m::server_name_ok(&word(&mut it)) as i64).to_string(),
            "E" => ($m::ext_is_code(&word(&mut it)) as i64).to_string(),
            "T" => ($m::file_text_hit(number(&mut it), number(&mut it), &word(&mut it)) as i64).to_string(),
            "A" => $m::entry_action(flag(&mut it), flag(&mut it), number(&mut it), number(&mut it), flag(&mut it)).to_string(),
            "W" => {
                let ok = flag(&mut it);
                let platform = number(&mut it);
                show_ints($m::word_picks(&words(&mut it), ok, platform).ints())
            }
            "I" => {
                let max = number(&mut it);
                let have = number(&mut it);
                let ids = words(&mut it);
                let present: Vec<i64> = (0..ids.len()).map(|_| number(&mut it)).collect();
                let arrays: Vec<i64> = (0..ids.len()).map(|_| number(&mut it)).collect();
                show_ints($m::id_pick(&ids, &present, &arrays, max, have).ints())
            }
            "C" => show_ints(&[$m::max_files(), $m::mcp_pick_limit(), $m::max_names(), $m::max_bytes(), $m::max_walk_up()]),
            "X" => world!($m, load_world(&mut it)),
            _ => panic!("unknown case"),
        }
    }};
}

fn time(lane: &str, rounds: usize, f: impl Fn() -> u64) {
    let check = black_box(f());
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let start = Instant::now();
        black_box(f());
        times.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    println!("{{\"lane\":\"{lane}\",\"median_ns\":{},\"check\":{check}}}", times[rounds / 2]);
}
macro_rules! lanes {
    (|$m:ident| $body:expr, $rounds:expr) => {{
        { use hd as $m; time("hand", $rounds, || $body); }
        { use compiled as $m; time("pruv", $rounds, || $body); }
    }};
}
fn perf(rounds: usize, cell: &str) {
    let width = if cell.ends_with("_m") { 24 } else { 100 };
    let side = "a".repeat(width);
    let id = format!("{side}@{side}");
    let text = format!("{}claude/channel", "x".repeat(1024 * 1024));
    match cell {
        "plugin_m" | "plugin_l" =>
            lanes!(|m| (0..100_000).map(|_| m::plugin_id_ok(black_box(&id)) as u64).sum(), rounds),
        "server_m" | "server_l" =>
            lanes!(|m| (0..100_000).map(|_| m::server_name_ok(black_box(&side)) as u64).sum(), rounds),
        "text_l" =>
            lanes!(|m| (0..12).map(|_| m::file_text_hit(text.len() as i64, 4194304, black_box(&text)) as u64).sum(), rounds),
        "tiny" =>
            lanes!(|m| (0..1_000_000).map(|i| m::entry_action(black_box(i % 2 == 0), true, i % 3, i % 4, true) as u64).sum(), rounds),
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let cases = std::fs::read_to_string(&args[2]).unwrap();
            for line in cases.lines() { println!("{}\t{}", case!(hd, line), case!(compiled, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
