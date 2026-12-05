#![allow(dead_code, clippy::ptr_arg)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{fs, hint::black_box, time::Instant};

fn decode(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn encode(s: &str) -> String {
    use std::fmt::Write;
    if s.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(2 * s.len());
    for b in s.bytes() { write!(&mut out, "{b:02x}").unwrap(); }
    out
}
fn as_bool(s: &str) -> bool { s == "1" }
fn as_int(s: &str) -> i64 { s.parse().unwrap() }
fn list<T>(s: &str, parse: fn(&str) -> T) -> Vec<T> {
    if s == "_" { return Vec::new(); }
    s.split(',').map(parse).collect()
}
fn ints(v: &[i64]) -> String {
    if v.is_empty() { return "_".into(); }
    v.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}
fn span(s: &str, lo: i64, hi: i64) -> &str { &s[lo as usize..hi as usize] }
fn title(s: &str, r: &[i64]) -> String {
    assert_eq!(r.len(), 3);
    let mut out = span(s, r[0], r[1]).to_owned();
    match r[2] {
        0 => (),
        1 => out.push('…'),
        n => panic!("invalid ellipsis flag {n}"),
    }
    encode(&out)
}
fn why(reason: &str, next: &str, r: &[i64]) -> String {
    assert_eq!(r.len(), 3);
    let s = match r[0] { 0 => next, 1 => reason, n => panic!("invalid source {n}") };
    encode(span(s, r[1], r[2]))
}
fn error_range(s: &str, r: &[i64]) -> String {
    assert_eq!(r.len(), 2);
    encode(span(s, r[0], r[1]))
}

trait TextOutput {
    fn as_text(&self) -> &str;
}
impl TextOutput for String {
    fn as_text(&self) -> &str { self }
}
#[cfg(llvm_lane)]
impl TextOutput for sol::pruv_owned::PruvOwned<u8> {
    fn as_text(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
}

macro_rules! call {
    ($lane:ident, $entry:expr, $args:expr) => {{
        let a = $args;
        match $entry {
            "title_limit" => $lane::title_limit().to_string(),
            "detail_limit" => $lane::detail_limit().to_string(),
            "error_limit" => $lane::error_limit().to_string(),
            "image_limit" => $lane::image_limit().to_string(),
            "query_end" => encode(span(&decode(a[0]), 0, $lane::query_end(&decode(a[0])))),
            "head_len" => encode(span(&decode(a[0]), 0, $lane::head_len(&decode(a[0])))),
            "tail_start" => { let s = decode(a[0]); encode(span(&s, $lane::tail_start(&decode(a[0])), s.len() as i64)) },
            "first_line_end" => $lane::first_line_end(&decode(a[0]), as_int(a[1]), as_int(a[2])).to_string(),
            "title_range" => title(&decode(a[0]), $lane::title_range(&decode(a[0])).as_slice()),
            "title_cut" => i64::from($lane::title_cut(&decode(a[0]))).to_string(),
            "why_range" => why(&decode(a[0]), &decode(a[1]), $lane::why_range(&decode(a[0]), &decode(a[1])).as_slice()),
            "tool_class" => $lane::tool_class(&decode(a[0])).to_string(),
            "asks_user" => i64::from($lane::asks_user(&decode(a[0]))).to_string(),
            "plan_file" => i64::from($lane::plan_file(&decode(a[0]), as_bool(a[1]), as_bool(a[2]))).to_string(),
            "file_field" => $lane::file_field(as_bool(a[0]), as_bool(a[1]), as_bool(a[2])).to_string(),
            "is_image_path" => i64::from($lane::is_image_path(&decode(a[0]))).to_string(),
            "result_text" => encode($lane::result_text(&list(a[0], as_int), &list(a[1], decode)).as_text()),
            "is_created" => i64::from($lane::is_created(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3]))).to_string(),
            "change_field" => $lane::change_field(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3])).to_string(),
            "created_content_field" => $lane::created_content_field(as_bool(a[0]), as_bool(a[1])).to_string(),
            "created_end" => $lane::created_end(&decode(a[0])).to_string(),
            "created_line_count" => $lane::created_line_count(&decode(a[0])).to_string(),
            "created_text_diff" => encode($lane::created_text_diff(&decode(a[0])).as_text()),
            "prefix_lines" => encode($lane::prefix_lines(&decode(a[0]), as_bool(a[1])).as_text()),
            "patch_added" => $lane::patch_added(&list(a[0], decode)).to_string(),
            "patch_removed" => $lane::patch_removed(&list(a[0], decode)).to_string(),
            "patch_diff" => encode($lane::patch_diff(&list(a[0], decode), &list(a[1], decode), &list(a[2], as_int)).as_text()),
            "proposed_parts" => ints($lane::proposed_parts(&decode(a[0]), &list(a[1], as_int), as_bool(a[2]), as_bool(a[3])).as_slice()),
            "web_status" => $lane::web_status(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3]), as_bool(a[4]), as_bool(a[5]), as_bool(a[6])).to_string(),
            "keep_final_url" => i64::from($lane::keep_final_url(as_bool(a[0]), &decode(a[1]), &decode(a[2]))).to_string(),
            "keep_web_code" => i64::from($lane::keep_web_code(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]))).to_string(),
            "web_error_range" => error_range(&decode(a[0]), $lane::web_error_range(&decode(a[0])).as_slice()),
            "web_code_error" => encode($lane::web_code_error(&decode(a[0]), &decode(a[1])).as_text()),
            "put_code" => $lane::put_code(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_int(a[3]), as_int(a[4])).to_string(),
            "keep_prior" => i64::from($lane::keep_prior(as_bool(a[0]), as_bool(a[1]))).to_string(),
            "todo_done" => $lane::todo_done(&list(a[0], decode)).to_string(),
            "todo_detail" => encode($lane::todo_detail(&list(a[0], decode), &list(a[1], decode)).as_text()),
            e => panic!("unknown entry {e}"),
        }
    }};
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "cases" {
        for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let a = &fields[3..];
            println!("{}\t{}", call!(hand, fields[0], a), call!(sol, fields[0], a));
        }
        return;
    }
    assert_eq!(args[1], "perf");
    let rounds: usize = args[2].parse().unwrap();
    match args[3].as_str() {
        "M" => {
            let titles: Vec<_> = (0..100_000).map(|i| format!(" # **{i}**\n next")).collect();
            let names = ["Bash", "PowerShell", "Read", "Grep", "Glob", "Agent", "ExitPlanMode", "other"];
            measure("title_cut", rounds,
                || for s in &titles { black_box(hand::title_cut(black_box(s))); },
                || for s in &titles { black_box(sol::title_cut(black_box(s))); });
            measure("tool_class", rounds,
                || for i in 0..1_000_000 { black_box(hand::tool_class(black_box(names[i % names.len()]))); },
                || for i in 0..1_000_000 { black_box(sol::tool_class(black_box(names[i % names.len()]))); });
        }
        "L" => {
            let content = "한 줄 text\n".repeat(20_000);
            measure("created_text_diff", rounds,
                || { black_box(hand::created_text_diff(black_box(&content))); },
                || { black_box(sol::created_text_diff(black_box(&content))); });
        }
        cell => panic!("unknown cell {cell}"),
    }
}
fn measure(name: &str, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    fn time(run: &impl Fn()) -> u128 {
        let start = Instant::now();
        run();
        start.elapsed().as_nanos()
    }
    let (mut a, mut b) = (Vec::with_capacity(rounds), Vec::with_capacity(rounds));
    for round in 0..rounds {
        if round % 2 == 0 {
            a.push(time(&hand));
            b.push(time(&pruv));
        } else {
            b.push(time(&pruv));
            a.push(time(&hand));
        }
    }
    a.sort_unstable();
    b.sort_unstable();
    println!("{name}\t{}\t{}", a[rounds / 2], b[rounds / 2]);
}
