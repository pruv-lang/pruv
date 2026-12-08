#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{End, Kind, Manual, Phase, Why};

// hand: slices and Option<&str>; rs/rust: the crate records behind `&Vec` / `&Option<String>`; rs/llvm: pruv_elements
// records (PruvText, PruvOption) and PruvOwned<Pair>. Each lane's `ty` turns neutral data into its records before timing.
#[cfg(lane_hand)]
mod ty {
    use super::sol::{self, End, Kind, Why};
    pub type DetailT = sol::Detail;
    pub type EndedT = sol::Ended;
    pub type OutT = sol::InstallOut;
    pub type Pairs = Vec<sol::Pair>;
    pub type Text = String;
    pub fn detail(kind: Kind, tail: &str, raws: &Vec<String>, fallback: &Option<String>, manual: &str) -> DetailT {
        sol::detail_of(kind, tail, raws, fallback.as_deref(), manual)
    }
    pub fn detail_parts(d: &DetailT) -> (&str, usize, &str, Option<&str>) { (&d.detail, d.key as usize, &d.lines, d.command.as_deref()) }
    pub fn classify(ok: bool, kind: Kind, raw: &Option<String>, tail: &str, detail: &str) -> Why {
        sol::classify_update(ok, kind, raw.as_deref(), tail, detail)
    }
    pub fn ended(why: End, code: Option<i64>, tail: &str) -> EndedT { sol::Ended { why, code, tail: tail.to_string() } }
    pub fn out_parts(o: &OutT) -> (bool, usize, &str, &str, bool) { (o.ok, o.kind as usize, &o.detail, &o.lines, o.raw) }
    pub fn pairs(list: &[(String, String)]) -> Pairs { list.iter().map(|(k, v)| sol::Pair { key: k.clone(), value: v.clone() }).collect() }
    pub fn pair_list(p: &Pairs) -> Vec<(&str, &str)> { p.iter().map(|x| (x.key.as_str(), x.value.as_str())).collect() }
    pub fn pair_count(p: &Pairs) -> usize { p.len() }
    pub fn text_str(p: &Text) -> &str { p }
}
#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::sol::{self, End, Kind, Why};
    pub type DetailT = sol::Detail;
    pub type EndedT = sol::Ended;
    pub type OutT = sol::InstallOut;
    pub type Pairs = Vec<sol::Pair>;
    pub type Text = String;
    pub fn detail(kind: Kind, tail: &str, raws: &Vec<String>, fallback: &Option<String>, manual: &str) -> DetailT {
        sol::detail_of(kind, tail, raws, fallback, manual)
    }
    pub fn detail_parts(d: &DetailT) -> (&str, usize, &str, Option<&str>) { (&d.detail, d.key as usize, &d.lines, d.command.as_deref()) }
    pub fn classify(ok: bool, kind: Kind, raw: &Option<String>, tail: &str, detail: &str) -> Why {
        sol::classify_update(ok, kind, raw, tail, detail)
    }
    pub fn ended(why: End, code: Option<i64>, tail: &str) -> EndedT { sol::Ended { why, code, tail: tail.to_string() } }
    pub fn out_parts(o: &OutT) -> (bool, usize, &str, &str, bool) { (o.ok, o.kind as usize, &o.detail, &o.lines, o.raw) }
    pub fn pairs(list: &[(String, String)]) -> Pairs { list.iter().map(|(k, v)| sol::Pair { key: k.clone(), value: v.clone() }).collect() }
    pub fn pair_list(p: &Pairs) -> Vec<(&str, &str)> { p.iter().map(|x| (x.key.as_str(), x.value.as_str())).collect() }
    pub fn pair_count(p: &Pairs) -> usize { p.len() }
    pub fn text_str(p: &Text) -> &str { p }
}
#[cfg(lane_llvm)]
mod ty {
    use super::sol::{self, End, Kind, Why};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    pub type DetailT = e::Detail;
    pub type EndedT = e::Ended;
    pub type OutT = e::InstallOut;
    pub type Pairs = PruvOwned<e::Pair>;
    pub type Text = PruvText;
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    pub fn detail(kind: Kind, tail: &str, raws: &Vec<String>, fallback: &Option<String>, manual: &str) -> DetailT {
        sol::detail_of(kind, tail, raws, fallback, manual)
    }
    pub fn detail_parts(d: &DetailT) -> (&str, usize, &str, Option<&str>) {
        let key = match d.key { e::Key::Plain => 0, e::Key::Cancel => 1, e::Key::CancelPolicy => 2, e::Key::Execute => 3,
            e::Key::ExecutePolicy => 4, e::Key::Timeout => 5, e::Key::TimeoutPolicy => 6, e::Key::DownloadCurl => 7,
            e::Key::DownloadCurlPolicy => 8, e::Key::Download => 9, e::Key::DownloadPolicy => 10 };
        let command = match &d.command { PruvOption::Some(c) => Some(c.as_str()), PruvOption::None => None };
        (d.detail.as_str(), key, d.lines.as_str(), command)
    }
    pub fn classify(ok: bool, kind: Kind, raw: &Option<String>, tail: &str, detail: &str) -> Why {
        sol::classify_update(ok, kind, raw, tail, detail)
    }
    pub fn ended(why: End, code: Option<i64>, tail: &str) -> EndedT {
        let why = match why { End::Fine => e::End::Fine, End::Cancel => e::End::Cancel, End::Timeout => e::End::Timeout, End::Error => e::End::Error };
        e::Ended { why, code: match code { Some(c) => PruvOption::Some(c), None => PruvOption::None }, tail: text(tail) }
    }
    pub fn out_parts(o: &OutT) -> (bool, usize, &str, &str, bool) {
        let kind = match o.kind { e::Kind::Fine => 0, e::Kind::Download => 1, e::Kind::Execute => 2, e::Kind::Timeout => 3, e::Kind::Cancel => 4 };
        (o.ok, kind, o.detail.as_str(), o.lines.as_str(), o.raw)
    }
    pub fn pairs(list: &[(String, String)]) -> Pairs {
        let mut out = PruvOwned::with_capacity(list.len());
        for (k, v) in list { out.push(e::Pair { key: text(k), value: text(v) }); }
        out
    }
    pub fn pair_list(p: &Pairs) -> Vec<(&str, &str)> { p.as_slice().iter().map(|x| (x.key.as_str(), x.value.as_str())).collect() }
    pub fn pair_count(p: &Pairs) -> usize { p.len() }
    pub fn text_str(p: &Text) -> &str { p.as_str() }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn none(&mut self) -> bool {
        if self.0.clone().next() == Some("~") { self.token(); true } else { false }
    }
    fn opt(&mut self) -> Option<String> { if self.none() { None } else { Some(self.text()) } }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> { if self.none() { None } else { Some(self.integer()) } }
    fn opt_flag(&mut self) -> Option<bool> { if self.none() { None } else { Some(self.flag()) } }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }

const KINDS: [&str; 5] = ["ok", "download", "execute", "timeout", "cancel"];
const KEYS: [&str; 11] = ["-", "wireEngine.install.fail.cancel", "wireEngine.install.fail.cancelPolicy", "wireEngine.install.fail.execute",
    "wireEngine.install.fail.executePolicy", "wireEngine.install.fail.timeout", "wireEngine.install.fail.timeoutPolicy",
    "wireEngine.install.fail.downloadCurl", "wireEngine.install.fail.downloadCurlPolicy", "wireEngine.install.fail.download",
    "wireEngine.install.fail.downloadPolicy"];
fn kind_of(n: usize) -> Kind { [Kind::Fine, Kind::Download, Kind::Execute, Kind::Timeout, Kind::Cancel][n] }
fn end_of(n: usize) -> End { [End::Fine, End::Cancel, End::Timeout, End::Error][n] }

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "K" => {
            let (npm, sourced, windows) = (t_.flag(), t_.flag(), t_.flag());
            let (unix, win) = (t_.text(), t_.text());
            match sol::manual_pick(npm, sourced, windows) {
                Manual::UseNpm => "err wireEngine.install.useNpm".to_string(),
                Manual::Windows => format!("cmd {}", hex(&win)),
                Manual::Unix => format!("cmd {}", hex(&unix)),
            }
        }
        "S" => {
            let tail = t_.text();
            hex(text_str(&sol::snap_tail(&tail, t_.flag())))
        }
        "D" => {
            let kind = kind_of(t_.number());
            let tail = t_.text();
            let n = t_.number();
            let raws: Vec<String> = (0..n).map(|_| t_.text()).collect();
            let fallback = t_.opt();
            let manual = t_.text();
            let d = detail(kind, &tail, &raws, &fallback, &manual);
            let (text, key, lines, command) = detail_parts(&d);
            format!("{}|{}|{}|{}", hex(text), KEYS[key], hex(lines), opt_hex(command))
        }
        "P" => {
            let n = t_.number();
            let raws: Vec<String> = (0..n).map(|_| t_.text()).collect();
            format!("{} {}", sol::policy_hit(&raws) as u8, sol::exec_policy_hit(&raws) as u8)
        }
        "Q" => hex(text_str(&sol::quote_win_arg(&t_.text()))),
        "F" => {
            let v: Vec<u64> = (0..6).map(|_| t_.token().parse().unwrap()).collect();
            sol::file_replaced(v[0], v[1], v[2], v[3], v[4], v[5]).to_string()
        }
        "H" => match sol::phase_of_stage(&t_.text()) { Phase::Installing => "installing", Phase::Receiving => "receiving" }.to_string(),
        "W" => {
            let why = end_of(t_.number());
            let code = t_.opt_int();
            KINDS[sol::map_windows_kind(why, code, &t_.text()) as usize].to_string()
        }
        "R" => {
            let why = end_of(t_.number());
            let code = t_.opt_int();
            let ended = ended(why, code, &t_.text());
            let out = sol::plan_result(&ended);
            let (ok, kind, text, lines, raw) = out_parts(&out);
            let key = ["-", "-", "wireEngine.update.failed", "wireEngine.update.timeout", "wireEngine.update.cancelled"][kind];
            let arg = if kind == 2 { hex(lines) } else { "-".to_string() };
            format!("{ok}|{}|{}|{key}|{arg}|{raw}", KINDS[kind], hex(text))
        }
        "C" => {
            let ok = t_.flag();
            let kind = kind_of(t_.number());
            let raw = t_.opt();
            let (tail, text) = (t_.text(), t_.text());
            match classify(ok, kind, &raw, &tail, &text) {
                Why::Same => "orig|~".to_string(),
                Why::Busy => "wireEngine.update.busy|~".to_string(),
                Why::Permission => format!("wireEngine.update.permission|{}", hex("CMD")),
            }
        }
        "E" => {
            let windows = t_.flag();
            let nb = t_.number();
            let base: Vec<(String, String)> = (0..nb).map(|_| (t_.text(), t_.text())).collect();
            let ne = t_.number();
            let extra: Vec<(String, String)> = (0..ne).map(|_| (t_.text(), t_.text())).collect();
            let merged = sol::merge_env(&pairs(&base), &pairs(&extra), windows);
            let list = pair_list(&merged);
            if list.is_empty() { "-".to_string() } else {
                list.iter().map(|(k, v)| format!("{}={}", hex(k), hex(v))).collect::<Vec<_>>().join(",")
            }
        }
        "N" => {
            let tail = t_.text();
            let label = t_.text();
            let found = sol::not_found(&tail, &label);
            format!("{}|{}|{}", hex(&found.detail), hex(&label), hex(&found.line))
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

fn lines_text(seed: usize, bytes: usize) -> String {
    let mut out = String::with_capacity(bytes + 64);
    let mut i = 0usize;
    while out.len() < bytes {
        let k = (seed * 7919 + i * 104729) % 1_000_003;
        write!(out, "step {i}: 내려받는 중 {k} bytes ok\n").unwrap();
        i += 1;
    }
    out
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results. Counts are
// scaled down from the brief (README lists both).
fn smoke(rounds: usize) {
    // detail_of M: 1000 calls x 10 tails of 8 KB with 3 raw tails each; L: 100 calls x 10 tails of 64 KB.
    let raws: Vec<Vec<String>> = (0..10usize).map(|s| (0..3usize).map(|r| {
        let mut t = lines_text(s * 3 + r, 2048);
        if s % 5 == 0 && r == 2 { t.push_str("Running scripts is disabled on this system"); }
        t
    }).collect()).collect();
    let fallback = Some("curl이 파일을 받지 못했어.".to_string());
    for (name, bytes, calls) in [("detail_of M", 8 * 1024usize, 1000usize), ("detail_of L", 64 * 1024, 100)] {
        let tails: Vec<String> = (0..10usize).map(|s| lines_text(s, bytes)).collect();
        cell(name, rounds, || {
            let mut sum = 0usize;
            for i in 0..calls {
                for s in 0..10usize {
                    let d = black_box(detail(kind_of(1 + (i + s) % 4), black_box(&tails[s]), black_box(&raws[s]), &fallback, "irm x | iex"));
                    sum += detail_parts(&d).0.len();
                }
            }
            sum
        });
    }
    // quote_win_arg M: 100000 args of 64 bytes.
    let args: Vec<String> = (0..1024usize).map(|i| match i % 4 {
        0 => format!("C:\\Program Files\\Lair {i}\\engine\\bin\\tool.exe --flag=value-{:08}", i * 31),
        1 => format!("--message=\"say \\\"hi\\\" to {i}\" and C:\\path\\to\\dir\\\\ end-{:012}", i),
        2 => format!("plain-argument-without-spaces-{i}-{:032}", i * 7),
        _ => format!("탭\t과 공백 {i} 섞인 인자 \\\\\" 끝 {:016}", i),
    }).collect();
    cell("quote_win_arg M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += text_str(&black_box(sol::quote_win_arg(black_box(&args[i % 1024])))).len(); }
        sum
    });
    // classify_update M: 10000 calls x 10 results of 8 KB.
    let results: Vec<(Option<String>, String, String)> = (0..10usize).map(|s| {
        let mut tail = lines_text(s + 40, 8 * 1024);
        if s % 4 == 3 { tail.push_str("Error: EPERM: operation not permitted"); }
        (if s % 3 == 0 { None } else { Some(lines_text(s + 80, 1024)) }, tail, format!("실행 실패.\nline {s}"))
    }).collect();
    cell("classify_update M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1000usize {
            for (raw, tail, text) in &results {
                sum += black_box(classify(false, kind_of(1 + i % 2), black_box(raw), black_box(tail), text)) as usize;
            }
        }
        sum
    });
    // merge_env M: 200 base x 20 extra, 5000 calls, Windows rule.
    let base: Pairs = pairs(&(0..200usize).map(|i| (format!("VAR_{i}_NAME"), format!("value-{i}-{}", "x".repeat(i % 40)))).collect::<Vec<_>>());
    let extra: Pairs = pairs(&(0..20usize).map(|i| (if i % 2 == 0 { format!("var_{}_name", i * 10) } else { format!("PLAN_{i}") }, format!("p{i}"))).collect::<Vec<_>>());
    cell("merge_env M", rounds, || {
        let mut sum = 0usize;
        for i in 0..5000usize { sum += pair_count(&black_box(sol::merge_env(black_box(&base), black_box(&extra), i % 4 != 0))); }
        sum
    });
    // policy_hit M: 100000 calls over 3 short raw tails.
    let short: Vec<Vec<String>> = (0..16usize).map(|s| (0..3usize).map(|r| {
        let mut t = format!("downloading part {s}-{r} from https://example.invalid/pkg ok");
        if s % 8 == 7 && r == 1 { t.push_str(" curl: (35) schannel"); }
        t
    }).collect()).collect();
    cell("policy_hit M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { sum += black_box(sol::policy_hit(black_box(&short[i % 16]))) as usize; }
        sum
    });
    // phase / file_replaced / plan_result: tiny cells, 1000000 / 1000000 / 100000 calls.
    let stages = ["execute".to_string(), "download".to_string(), String::new(), "execute-x".to_string()];
    cell("phase_of_stage S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(sol::phase_of_stage(black_box(&stages[i % 4]))) as usize; }
        sum
    });
    cell("file_replaced S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000u64 { sum += black_box(sol::file_replaced(black_box(i % 97), i % 89, 7, i % 13, 7, i % 13 + (i % 5 == 0) as u64)) as usize; }
        sum
    });
    let ends: Vec<EndedT> = (0..8usize).map(|i| ended(end_of(i % 4), if i % 3 == 0 { None } else { Some((i % 2) as i64) },
        &lines_text(i, 512))).collect();
    cell("plan_result S", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize { let o = black_box(sol::plan_result(black_box(&ends[i % 8]))); sum += out_parts(&o).2.len(); }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
