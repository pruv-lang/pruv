#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::time::Instant;

trait Text {
    fn as_bytes(&self) -> &[u8];
}
impl Text for String {
    fn as_bytes(&self) -> &[u8] { String::as_bytes(self) }
}
@OUTIMPL@

fn hex(s: &impl Text) -> String {
    s.as_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Wire<'a>(std::str::SplitWhitespace<'a>);
impl Wire<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() != 0 }
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn list<T>(&mut self, read: fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }
}

struct Walk {
    roles: Vec<i64>,
    cancelled: Vec<bool>,
    stub: Vec<bool>,
    notify: Vec<bool>,
    has_id: Vec<bool>,
    ids: Vec<String>,
    has_parent: Vec<bool>,
    parents: Vec<String>,
    prompts: Vec<String>,
    names: Vec<String>,
    notes: Vec<String>,
    ends: Vec<i64>,
}
impl Walk {
    fn read(w: &mut Wire<'_>) -> Self {
        Self {
            roles: w.list(Wire::number), cancelled: w.list(Wire::flag), stub: w.list(Wire::flag),
            notify: w.list(Wire::flag), has_id: w.list(Wire::flag), ids: w.list(Wire::string),
            has_parent: w.list(Wire::flag), parents: w.list(Wire::string), prompts: w.list(Wire::string),
            names: w.list(Wire::string), notes: w.list(Wire::string), ends: w.list(Wire::number),
        }
    }
}
macro_rules! walk {
    ($lane:ident, $a:expr, $codes:expr, $turns:expr) => {
        $lane::steer_or_turn(&$a.roles, &$a.cancelled, &$a.stub, &$a.notify, &$a.has_id, &$a.ids,
            &$a.has_parent, &$a.parents, &$a.prompts, &$a.names, &$a.notes, &$a.ends, $codes, $turns)
    };
}

macro_rules! usage {
    ($lane:ident, $w:expr) => {{
        let (primary_object, primary_input, primary_output) = ($w.flag(), $w.flag(), $w.flag());
        let primary_values = ($w.number(), $w.flag(), $w.number(), $w.number());
        let (fallback_object, fallback_input, fallback_output) = ($w.flag(), $w.flag(), $w.flag());
        let fallback_values = ($w.number(), $w.flag(), $w.number(), $w.number());
        let (previous, old_input, old_cached_ok, old_cached, old_output) =
            ($w.flag(), $w.number(), $w.flag(), $w.number(), $w.number());
        let (direct_in, direct_out, di, dc_ok, dc, dout) =
            ($w.flag(), $w.flag(), $w.number(), $w.flag(), $w.number(), $w.number());
        let (ci_ok, ci, co_ok, co, cc_ok, cc, cr_ok, cr) =
            ($w.flag(), $w.number(), $w.flag(), $w.number(), $w.flag(), $w.number(), $w.flag(), $w.number());
        let primary = $lane::totals_present(primary_object, primary_input, primary_output);
        let fallback = $lane::totals_present(fallback_object, fallback_input, fallback_output);
        let (input, cached_ok, cached, output) = if primary { primary_values } else { fallback_values };
        let kind = $lane::usage_kind(primary || fallback, direct_in, direct_out, ci_ok, co_ok);
        let (known, i, o, cp, c) = match kind {
            1 if $lane::usage_delta_known(input, cached_ok, cached, output, previous, old_input,
                    old_cached_ok, old_cached, old_output) => {
                let cp = $lane::usage_delta_cached_present(cached_ok, previous, old_cached_ok);
                (true, $lane::usage_delta_input(input, previous, old_input),
                    $lane::usage_delta_output(output, previous, old_output), cp,
                    if cp { $lane::usage_delta_cached(cached, previous, old_cached) } else { 0 })
            }
            2 => (true, di, dout, dc_ok, dc),
            3 if $lane::claude_usage_present(ci_ok, co_ok) => (true,
                $lane::claude_usage_input(ci_ok, ci, cc_ok, cc, cr_ok, cr),
                $lane::claude_usage_output(co_ok, co), true, $lane::claude_usage_cached(cr_ok, cr)),
            _ => (false, 0, 0, false, 0),
        };
        println!("[{primary},{fallback},{kind},{known},{i},{o},{cp},{c}]");
    }};
}

macro_rules! place {
    ($lane:ident, $turns:expr, $steers:expr, $outcomes:expr) => {{
        let n = $outcomes.len();
        let mut owners = vec![-1; n];
        let mut attached = vec![false; n];
        let mut copied = vec![false; n];
        let mut noted = vec![false; n];
        $lane::attachment_place(&$turns, &$steers, &$outcomes, &mut owners, &mut attached, &mut copied, &mut noted);
        (owners, attached, copied, noted)
    }};
}

macro_rules! collection_case {
    ($lane:ident, $op:expr, $w:expr) => {
        match $op {
            "body" => {
                let kinds = $w.list(Wire::number);
                let texts = $w.list(Wire::string);
                println!("{:?}", hex(&$lane::body_of(&kinds, &texts)));
            }
            "suggestions" => {
                let body = $w.string();
                let source = $lane::suggestion_source($w.number());
                let mut flags = $w.list(Wire::flag);
                let mut items = $w.list(Wire::string);
                if source == 0 {
                    items = $lane::split_reply_suggestions(&body);
                    flags = vec![true; items.len()];
                }
                let out = $lane::suggestions_kept(&flags, &items);
                println!("[{source},{:?}]", out.as_slice());
            }
            "files" => {
                let known = $w.list(Wire::string);
                let paths = $w.list(Wire::string);
                let ok = $w.list(Wire::flag);
                println!("{:?}", $lane::dedup_result_files(&known, &paths, &ok).as_slice());
            }
            "models" => {
                let known = $w.list(Wire::string);
                let models = $w.list(Wire::string);
                println!("{:?}", $lane::dedup_models(&known, &models).as_slice());
            }
            "finish" => {
                let (base, copied_head, notes_head) = ($w.string(), $w.string(), $w.string());
                let steers = $w.list(Wire::number);
                let names = $w.list(Wire::string);
                let notes = $w.list(Wire::string);
                let outcomes = $w.list(Wire::number);
                let reasons = $w.list(Wire::string);
                let (owners, attached, copied, noted) = place!($lane, vec![0; outcomes.len()], steers, outcomes);
                let mut names_by_owner = [Vec::new(), Vec::new()];
                let mut notes_by_owner = [Vec::new(), Vec::new()];
                for (i, &owner) in owners.iter().enumerate() {
                    if copied[i] { names_by_owner[owner as usize].push(names[i].clone()); }
                    if noted[i] {
                        let line = $lane::note_line(&notes[i], &reasons[i]);
                        notes_by_owner[owner as usize].push(String::from_utf8(line.as_bytes().to_vec()).unwrap());
                    }
                }
                let finish = |i: usize| hex(&$lane::finish_text(&base, &copied_head, &names_by_owner[i],
                    &notes_head, &notes_by_owner[i]));
                println!("[{owners:?},{attached:?},{copied:?},{noted:?},{:?},{:?}]", finish(0), finish(1));
            }
            op => panic!("unknown operation {op}"),
        }
    };
}
macro_rules! walk_case {
    ($lane:ident, $w:expr) => {{
        let a = Walk::read(&mut $w);
        let mut codes = vec![-1; a.roles.len()];
        let mut turns = codes.clone();
        let count = walk!($lane, a, &mut codes, &mut turns);
        println!("[{count},{codes:?},{turns:?}]");
    }};
}
// rs/llvm has no C ABI for steer_or_turn (read Vec<String> next to inout), so its input has no walk cases.
macro_rules! no_walk_case {
    ($lane:ident, $w:expr) => { panic!("the walk requires the Rust backend") };
}

macro_rules! cases {
    ($lane:ident, $input:expr, $walk:ident) => {
        for line in $input.lines() {
            let mut w = Wire(line.split_whitespace());
            let op = w.0.next().unwrap();
            match op {
                "constants" => println!("{:?}", [$lane::steer_limit(), $lane::path_max(), $lane::suggestion_cap(),
                    $lane::model_cap(), $lane::file_cap(), $lane::item_max()]),
                "first" => println!("{:?}", hex(&$lane::first_line(&w.string(), w.number()))),
                "attachment" => {
                    let name = $lane::attachment_name_code(w.flag(), w.flag(), w.flag(), w.flag());
                    let (has_name, nonempty, has_path, path_nonempty, url) =
                        (w.flag(), w.flag(), w.flag(), w.flag(), w.string());
                    println!("[{name},{},{}]", $lane::upload_prefix_len(&url),
                        $lane::attachment_code(has_name, nonempty, has_path, path_nonempty, &url));
                }
                "path" => {
                    let src = $lane::result_path_source(w.flag(), w.flag(), &w.string());
                    println!("[{src},{}]", $lane::result_path_ok(&w.string(), w.flag()));
                }
                "usage" => usage!($lane, w),
                "fits" => println!("{}", $lane::steer_fits(w.number(), w.number(), w.number())),
                "suggestion-source" => println!("{}", $lane::suggestion_source(w.number())),
                "add" => {
                    let (has_a, ai, ao, acp, ac) = (w.flag(), w.number(), w.number(), w.flag(), w.number());
                    let (bi, bo, bcp, bc) = (w.number(), w.number(), w.flag(), w.number());
                    let cp = $lane::add_usage_cached_present(has_a, acp, bcp);
                    let c = if cp { $lane::add_usage_cached(has_a, ac, bc) } else { 0 };
                    println!("[{},{},{cp},{c}]", $lane::add_usage_input(has_a, ai, bi), $lane::add_usage_output(has_a, ao, bo));
                }
                "last" => {
                    let roles = w.list(Wire::number);
                    let flags = w.list(Wire::flag);
                    let times = w.list(Wire::number);
                    println!("{}", $lane::last_conversation(&roles, &flags, &times));
                }
                "reply" => {
                    let (body, prior, stub, error, prev) = (w.string(), w.string(), w.flag(), w.flag(), w.number());
                    let reply = hex(&$lane::reply_body(&body));
                    let joined = hex(&$lane::append_reply(&prior, &body));
                    let status = $lane::status_code(prev, stub, error, !reply.is_empty());
                    println!("[{reply:?},{joined:?},{status}]");
                }
                "title" => {
                    let opted = $lane::first_line(&w.string(), 80);
                    let source = $lane::first_line(&w.string(), 80);
                    let opted = std::str::from_utf8(Text::as_bytes(&opted)).unwrap();
                    let source = std::str::from_utf8(Text::as_bytes(&source)).unwrap();
                    println!("{}", $lane::title_source(opted, source));
                }
                "placement" => {
                    let turns = w.list(Wire::number);
                    let steers = w.list(Wire::number);
                    let outcomes = w.list(Wire::number);
                    let (owners, attached, copied, noted) = place!($lane, turns, steers, outcomes);
                    println!("[{owners:?},{attached:?},{copied:?},{noted:?}]");
                }
                "note" => println!("{:?}", hex(&$lane::note_line(&w.string(), &w.string()))),
                "walk" => $walk!($lane, w),
                _ => collection_case!($lane, op, w),
            }
            assert!(w.0.next().is_none(), "{op}: unused input");
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let n = 10_000;
    #[cfg(not(llvm_cells))]
    let rows = Walk {
        roles: (0..n).map(|i| if i % 3 == 2 { 2 } else { 1 }).collect(),
        cancelled: vec![false; n], stub: vec![false; n], notify: vec![false; n],
        has_id: vec![true; n], ids: (0..n).map(|i| format!("q{i}")).collect(),
        has_parent: (0..n).map(|i| i % 3 == 1).collect(),
        parents: (0..n).map(|i| format!("q{}", i - i % 3)).collect(),
        prompts: vec!["  이어서 😺  ".into(); n], names: vec![], notes: vec![], ends: vec![0; n],
    };
    #[cfg(not(llvm_cells))]
    let (mut codes, mut turns) = (vec![0; n], vec![0; n]);
    let known = vec!["/existing".to_string()];
    let paths: Vec<_> = (0..n).map(|i| format!("/file{}", i % 31)).collect();
    let ok = vec![true; n];
    macro_rules! timed {
        ($e:expr) => {{
            let start = Instant::now();
            black_box($e);
            start.elapsed().as_nanos()
        }};
    }
    macro_rules! cell {
        ($lane:ident) => {{
            #[cfg(not(llvm_cells))]
            let walk_ns = timed!(walk!($lane, black_box(&rows), &mut codes, &mut turns));
            #[cfg(llvm_cells)]
            let walk_ns = 0u128;
            let dedup_ns = timed!($lane::dedup_result_files(black_box(&known), black_box(&paths), &ok));
            [walk_ns, dedup_ns]
        }};
    }
    let mut hand = Vec::new();
    let mut pruv = Vec::new();
    for i in 0..rounds {
        if i % 2 == 0 {
            hand.push(cell!(hand));
            pruv.push(cell!(pruv));
        } else {
            pruv.push(cell!(pruv));
            hand.push(cell!(hand));
        }
    }
    for (col, label) in ["L walk", "M files"].iter().enumerate() {
        if cfg!(llvm_cells) && col == 0 { continue; }
        let mid = |samples: &[[u128; 2]]| {
            let mut values: Vec<_> = samples.iter().map(|a| a[col]).collect();
            values.sort_unstable();
            values[rounds / 2]
        };
        let (h, p) = (mid(&hand), mid(&pruv));
        println!("{label}: hand={h} ns pruv={p} ns ratio={:.3}", p as f64 / h as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    match args[1].as_str() {
        "hand" => cases!(hand, input, walk_case),
        #[cfg(all(not(hand_only), not(llvm_cells)))]
        "pruv" => cases!(pruv, input, walk_case),
        #[cfg(all(not(hand_only), llvm_cells))]
        "pruv" => cases!(pruv, input, no_walk_case),
        lane => panic!("unknown lane {lane}"),
    }
}
