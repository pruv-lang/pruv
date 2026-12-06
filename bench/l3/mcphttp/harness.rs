#[path = "@HAND@"]
#[allow(dead_code)]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
#[allow(dead_code)]
mod sol;

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

const MAX_BODY: i64 = 1_048_576;
const HOOK_BODY_MAX: i64 = 262_144;
const MAX_RECEIVING: i64 = 4;
const HOOK_RECEIVING_MAX: i64 = 8;
const MAX_CALLS: i64 = 8;
const EVENT_KEY_MAX: usize = 200;
const PORT: i64 = 5555;
const CHUNK: i64 = 65_536;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let hex = word.strip_prefix('x').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

// Pruv String results are String on rs/rust and PruvOwned<u8> on rs/llvm (run.py fills @OUTIMPL@ for llvm).
trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn encode_bytes(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in text.iter() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn enc<T: Bytes>(value: T) -> String {
    encode_bytes(value.u8s())
}

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

fn int(word: &str) -> i64 {
    word.parse().unwrap()
}

fn bit(value: bool) -> String {
    i64::from(value).to_string()
}

// Comma list of hex words, `-` is the empty list.
fn names(word: &str) -> Vec<String> {
    if word == "-" { Vec::new() } else { word.split(',').map(decode).collect() }
}

// Names joined with cumulative byte ends, the shape the entry takes.
fn joined(list: &[String]) -> (String, Vec<i64>) {
    let mut text = String::new();
    let mut ends = Vec::new();
    for name in list {
        text.push_str(name);
        ends.push(text.len() as i64);
    }
    (text, ends)
}

macro_rules! lane {
    ($module:ident, $evaluate:ident, $door:ident, $hook:ident) => {
        // One request to the main door, the host steps in the order of handle().
        fn $door(f: &[&str]) -> String {
            let [url, stopped, post, host, origin, authlen, autheq, ctype, dknown, dlen, recv, parse, isobj, jsonrpc,
                method, idkind, idtext, vtext, nametext, nameknown, args, att, genmove, calln, keyrun, cache, hasins,
                slugs, bodylen, chunked] = f else { panic!("invalid D row") };
            let (url, host, ctype) = (decode(url), decode(host), decode(ctype));
            let stopped = flag(stopped);
            let scan = $module::route_scan(&url);
            let slug = if scan.kind == 1 { &url[scan.from as usize..scan.to as usize] } else { "" };
            let known = names(slugs).iter().any(|s| s == slug);
            let picked = $module::route_pick(scan.kind, known);
            let relay = picked == 1;
            let host_good = $module::host_ok(&host, PORT, false);
            let json = $module::content_type_is_json(&ctype) == 1;
            let declared = flag(dknown);
            let verdict = $module::admit_verdict(stopped, picked != 404, flag(post), host_good, flag(origin),
                flag(authlen), flag(autheq), json, declared, int(dlen), MAX_BODY, int(recv), MAX_RECEIVING);
            if stopped {
                assert_eq!(verdict, 503);
                return "none".to_string();
            }
            if verdict != 0 {
                return format!("S{verdict}");
            }
            let total = int(bodylen);
            let mut running = 0;
            while running < total {
                let chunk = (total - running).min(CHUNK);
                if $module::read_verdict(running, chunk, MAX_BODY) == 413 {
                    return "S413".to_string();
                }
                running += chunk;
            }
            if $module::after_read(false, false) != 0 {
                return "none".to_string();
            }
            let _ = chunked;
            if !flag(parse) {
                return "S400:e-32700".to_string();
            }
            let id_kind = int(idkind);
            let method_text = decode(method);
            match $module::envelope_verdict(flag(isobj), flag(jsonrpc), *method != "-", id_kind) {
                1 | 3 => return "S400:e-32600".to_string(),
                2 => return "S202".to_string(),
                _ => {}
            }
            let same = int(genmove) == 0;
            let attached = match int(genmove) { 1 => true, 2 => false, _ => flag(att) };
            let code = $module::method_code(&method_text);
            match $module::dispatch_pick(code, relay) {
                10 => {
                    let bits = $module::initialize_shape(relay, flag(vtext), flag(hasins));
                    let name = if relay { enc($module::relay_name(slug)) } else { enc("appsrv".to_string()) };
                    format!("S200:init{bits}:{name}")
                }
                11 => "S200:ping".to_string(),
                12 => match $module::list_branch(attached, same, flag(cache)) {
                    0 => "S200:lrelay".to_string(),
                    1 => "S200:lcache".to_string(),
                    _ => "S200:e-32603".to_string(),
                },
                13 => "S200:lmain".to_string(),
                14 => {
                    let running_calls = int(calln) + int(keyrun);
                    match $module::call_precheck(attached, same, relay, flag(nameknown), flag(nametext), int(args),
                        flag(keyrun), running_calls, MAX_CALLS) {
                        0 => if $module::write_gate(false, same) && $module::can_write(false, false) {
                            "S200:ok".to_string()
                        } else {
                            "none".to_string()
                        },
                        1 => "S200:e-32000".to_string(),
                        2 | 3 => "S200:e-32602".to_string(),
                        4 => "S400:e-32600".to_string(),
                        _ => "S200:toomany".to_string(),
                    }
                }
                _ => "S200:e-32601".to_string(),
            }
        }

        // One request to the webhook door.
        fn $hook(f: &[&str]) -> String {
            let [url, post, host, evkind, evvalue, dknown, dlen, recv, decoded, hasingest, notfound, bodylen, chunked] = f
                else { panic!("invalid W row") };
            let (url, host, event) = (decode(url), decode(host), decode(evvalue));
            let path = $module::hook_path_pick(&url);
            let host_good = $module::host_ok(&host, PORT, true);
            let event_ok = $module::event_header_ok(int(evkind), &event, EVENT_KEY_MAX);
            let verdict = $module::hook_admit_verdict(path.a_from != 0, flag(post), host_good, event_ok,
                flag(dknown), int(dlen), HOOK_BODY_MAX, int(recv), HOOK_RECEIVING_MAX);
            if verdict != 0 {
                return format!("S{verdict}");
            }
            let total = int(bodylen);
            let mut running = 0;
            while running < total {
                let chunk = (total - running).min(CHUNK);
                if $module::read_verdict(running, chunk, HOOK_BODY_MAX) == 413 {
                    return "S413".to_string();
                }
                running += chunk;
            }
            let _ = chunked;
            format!("S{}", $module::hook_result_status(flag(decoded), flag(hasingest), flag(notfound)))
        }

        fn $evaluate(fields: &[&str]) -> String {
            match fields {
                ["D", rest @ ..] => $door(rest),
                ["W", rest @ ..] => $hook(rest),
                ["R", url, slugs] => {
                    let url = decode(url);
                    let scan = $module::route_scan(&url);
                    let slug = if scan.kind == 1 { &url[scan.from as usize..scan.to as usize] } else { "" };
                    let known = names(slugs).iter().any(|s| s == slug);
                    match $module::route_pick(scan.kind, known) {
                        0 => "0".to_string(),
                        1 => format!("1:{}", encode_bytes(slug.as_bytes())),
                        _ => "404".to_string(),
                    }
                }
                ["T", ct] => $module::content_type_is_json(&decode(ct)).to_string(),
                ["H", door, host, port] => bit($module::host_ok(&decode(host), int(port), *door == "k")),
                ["P", url] => {
                    let url = decode(url);
                    let p = $module::hook_path_pick(&url);
                    if p.a_from == 0 {
                        "-".to_string()
                    } else {
                        format!("{}/{}", encode_bytes(url[p.a_from as usize..p.a_to as usize].as_bytes()),
                            encode_bytes(url[p.b_from as usize..p.b_to as usize].as_bytes()))
                    }
                }
                ["E", kind, value, max] =>
                    bit($module::event_header_ok(int(kind), &decode(value), int(max) as usize)),
                ["Y", value] => bit($module::hook_type_kept(*value != "-", &decode(value))),
                ["K", path, idkind, idtext] =>
                    enc($module::call_key(&decode(path), int(idkind) == 2, &decode(idtext))),
                ["N", open_names, open_slugs, next_names, next_slugs] => {
                    let check = |a: &str, b: &str| {
                        let (oj, oe) = joined(&names(a));
                        let (nj, ne) = joined(&names(b));
                        $module::names_equal(&oj, &oe, &nj, &ne)
                    };
                    if check(open_names, next_names) != 0 {
                        "names".to_string()
                    } else if check(open_slugs, next_slugs) != 0 {
                        "slugs".to_string()
                    } else {
                        "ok".to_string()
                    }
                }
                ["Z", rawnull, stopped] => match $module::after_read(flag(rawnull), flag(stopped)) {
                    0 => "go".to_string(),
                    1 => "drop".to_string(),
                    _ => "503".to_string(),
                },
                ["V", aborted, same] => bit($module::write_gate(flag(aborted), flag(same))),
                ["U", sent, destroyed] => bit($module::can_write(flag(sent), flag(destroyed))),
                ["X", method, same, kind, text, keytext, path] => {
                    let code = $module::method_code(&decode(method));
                    let kind = int(kind);
                    let picked = $module::cancel_pick(code, flag(same), kind);
                    if picked && (kind == 1 || kind == 2)
                        && enc($module::call_key(&decode(path), kind == 2, &decode(text))) == *keytext {
                        "cancel".to_string()
                    } else {
                        "keep".to_string()
                    }
                }
                _ => panic!("invalid wire input"),
            }
        }
    };
}
lane!(hand, eval_hand, door_hand, hook_hand);
#[cfg(not(hand_only))]
lane!(sol, eval_pruv, door_pruv, hook_pruv);

fn preview(s: &str) -> &str {
    &s[..s.floor_char_boundary(120)]
}

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if &actual != expected {
            mismatches += 1;
            if mismatches <= 3 {
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0],
                    preview(expected), preview(&actual));
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

fn measure(repetitions: usize, call: &mut impl FnMut()) -> u128 {
    let start = Instant::now();
    for _ in 0..repetitions {
        call();
    }
    start.elapsed().as_nanos()
}

fn smoke_cell(name: &str, rounds: usize, repetitions: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
    hand();
    pruv();
    let (mut h, mut p) = (0, 0);
    for round in 0..rounds {
        if round % 2 == 0 {
            h += measure(repetitions, &mut hand);
            p += measure(repetitions, &mut pruv);
        } else {
            p += measure(repetitions, &mut pruv);
            h += measure(repetitions, &mut hand);
        }
    }
    println!("smoke {name}: {:.3}x Pruv/hand", p as f64 / h as f64);
}

#[cfg(not(hand_only))]
fn smoke(rounds: usize) {
    // 1 MiB webhook path with many `/`
    let url = format!("/hooks/{}", "a/".repeat(524_000));
    smoke_cell("hook_path_pick L", rounds, 20,
        || { black_box(hand::hook_path_pick(black_box(url.as_str())).a_from); },
        || { black_box(sol::hook_path_pick(black_box(url.as_str())).a_from); });
    // 64 KB Content-Type value
    let ct = format!("application/json{};charset=utf-8", " ".repeat(65_536));
    smoke_cell("content_type_is_json M", rounds, 200,
        || { black_box(hand::content_type_is_json(black_box(ct.as_str()))); },
        || { black_box(sol::content_type_is_json(black_box(ct.as_str()))); });
    // 20,000 names, the next set in the opposite order (set build with borrowed keys: LMAPKJ-P1)
    let open: Vec<String> = (0..20_000).map(|i| format!("tool_{i}")).collect();
    let next: Vec<String> = open.iter().rev().cloned().collect();
    let ((oj, oe), (nj, ne)) = (joined(&open), joined(&next));
    smoke_cell("names_equal L", rounds, 5,
        || { black_box(hand::names_equal(black_box(&oj), black_box(&oe), black_box(&nj), black_box(&ne))); },
        || { black_box(sol::names_equal(black_box(&oj), black_box(&oe), black_box(&nj), black_box(&ne))); });
    // tiny cross-object entries, smoke only (LMAPJE-P1 / LMAPKR-P1)
    smoke_cell("admit_verdict+call_precheck tiny", rounds, 2_000_000,
        || {
            let v = hand::admit_verdict(black_box(false), true, true, true, false, true, true, true, true, 10,
                MAX_BODY, 1, MAX_RECEIVING);
            black_box(hand::call_precheck(true, true, false, true, true, 1, false, black_box(v) + 2, MAX_CALLS));
        },
        || {
            let v = sol::admit_verdict(black_box(false), true, true, true, false, true, true, true, true, 10,
                MAX_BODY, 1, MAX_RECEIVING);
            black_box(sol::call_precheck(true, true, false, true, true, 1, false, black_box(v) + 2, MAX_CALLS));
        });
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand),
        #[cfg(not(hand_only))]
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv),
        #[cfg(not(hand_only))]
        [_, lane, rounds] if lane == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES or perf ROUNDS"),
    }
}
