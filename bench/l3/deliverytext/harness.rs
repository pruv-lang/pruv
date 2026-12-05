
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::{hint::black_box, time::Instant};

fn decode(s: &str) -> String {
    String::from_utf8(s.as_bytes().chunks_exact(2).map(|pair| {
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    }).collect()).unwrap()
}

fn encode(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in s.bytes() { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

// rs/rust returns String. The LLVM bindings expose the same owned bytes
// through PruvOwned::into_string.
trait IntoString {
    fn into_string(self) -> Result<String, std::string::FromUtf8Error>;
}
impl IntoString for String {
    fn into_string(self) -> Result<String, std::string::FromUtf8Error> { Ok(self) }
}

macro_rules! cases {
    ($port:ident, $words:ident, $kind:ident) => {{
        use $port::*;
        let words = &mut $words;
        let mut read = || words.next().unwrap();
        match $kind {
            "D" => {
                let mode: i64 = read().parse().unwrap();
                let status: i64 = read().parse().unwrap();
                let turn: i64 = read().parse().unwrap();
                let flags: i64 = read().parse().unwrap();
                let id = decode(read());
                let request = decode(read());
                let command = decode(read());
                let exit = decode(read());
                let timeout = decode(read());
                let file = decode(read());
                let file_error = decode(read());
                let error = decode(read());
                let reason = decode(read());
                let partial = decode(read());
                let task = decode(read());
                let result = decode(read());
                let activity = decode(read());
                let report = decode(read());
                let target = decode(read());
                let tail = decode(read());
                let bit = |bit| flags & bit != 0i64;
                let mut tools = Vec::new();
                let mut stages = Vec::new();
                let mut kinds = Vec::new();
                let mut messages = Vec::new();
                while let Some(tool) = words.next() {
                    tools.push(decode(tool));
                    stages.push(decode(words.next().unwrap()));
                    kinds.push(decode(words.next().unwrap()));
                    messages.push(decode(words.next().unwrap()));
                }
                let tag = "delivery";
                let mode = mode_code(mode);
                let is_command = mode == 1;
                let turn = match turn_label_code(bit(1), turn) {
                    1 => format!("direct({request})"),
                    2 => format!("nth({turn})"),
                    _ => "unknown-turn".to_owned(),
                };
                let attrs = attrs(
                    &["id", "target", "mode", "state", "turn"].map(str::to_owned).to_vec(),
                    &vec![id[..id_end(&id) as usize].to_owned(),
                          if is_command { "shell".into() } else { target },
                          format!("mode{mode}"), format!("status{status}"), turn],
                ).into_string().unwrap();
                let (task, body) = if is_command {
                    let exit = match exit_kind(status, !exit.is_empty()) {
                        1 => format!("timeout({timeout})"),
                        2 => "stopped".into(),
                        3 => "unknown".into(),
                        4 => "signal".into(),
                        _ => format!("code({exit})"),
                    };
                    let shown = &command[..command_end(&command) as usize];
                    let parts = vec![
                        format!("command({shown},{})", command_over(utf16_units(&command))), exit,
                        format!("file({file},{})", bit(2)), format!("file-error({file_error})"),
                        format!("note({error})"), "restart".into(), format!("unknown({reason})"),
                        format!("tail({})", if no_output(&result) { "no-output" } else { &result }),
                    ];
                    (String::new(), join_sections(&parts, "\n", false,
                        section_mask(!file.is_empty(), !file_error.is_empty(), !error.is_empty(), status)).into_string().unwrap())
                } else {
                    let total = utf16_units(&result);
                    let high = total > 8000 && utf16_units(&result[..cut_byte(&result, 6000) as usize]) == 5999;
                    let shown = result_cut(total, bit(4), status == 1, mode == 3, high);
                    let base = match body_code(status) {
                        1 => {
                            let mut base = result[..cut_byte(&result, shown) as usize].to_owned();
                            if shown != total { base.push_str(&format!("head({total},{shown},{id})")); }
                            if truncated_suffix(status, bit(8)) { base.push_str("truncated"); }
                            base
                        }
                        2 => "stopped-body".into(),
                        3 => "restart".into(),
                        4 => format!("unknown({reason})"),
                        _ => format!("failed({error})"),
                    };
                    let partial = if has_partial(status == 1, &partial) { format!("partial({partial})") } else { String::new() };
                    let failures = failures_text(&tools, &stages, &kinds, &messages).into_string().unwrap();
                    let failures = if messages.is_empty() { String::new() } else { format!("failures({failures})") };
                    let body = join_sections(&vec![base, partial, activity, failures], "\n", true, 15).into_string().unwrap();
                    (format!("task({})", &task[..task_end(&task) as usize]),
                     join_sections(&vec![report, body], "\n", true, 3).into_string().unwrap())
                };
                let safe = escape_close_tag(&body, tag).into_string().unwrap();
                let block = wrap_block(tag, &attrs, &task, &safe, is_command).into_string().unwrap();
                encode(&delivery_text("head", &vec![block, tail], bit(16), "steer-tail").into_string().unwrap())
            }
            "S" => {
                let mut b = || read() == "1";
                selection_mask(b(), b(), b(), b(), b(), b(), b(), b()).to_string()
            }
            "R" => {
                let mut b = || read() == "1";
                let requested = b();
                let direct = b();
                let command = b();
                let legacy = retry_legacy(requested, direct);
                let followed = retry_followed(b(), b(), command);
                let by_target = b();
                let engine = b();
                let target_mask = retry_target_mask(b(), b(), b(), b());
                let mut codes = Vec::new();
                for field in 0..5 {
                    let r: i64 = read().parse().unwrap();
                    let d: i64 = read().parse().unwrap();
                    let stored: i64 = read().parse().unwrap();
                    let value = retry_field(field, r, d, stored, legacy, followed, command, by_target, engine);
                    codes.push(value.to_string());
                    if field == 2 && value >= 3 { codes.push(target_mask.to_string()); }
                }
                codes.join(",")
            }
            "T" => task_source(read() == "1", read() == "1").to_string(),
            "Q" => {
                let mut take = || {
                    let task = decode(read());
                    let present = read().parse().unwrap();
                    let fields: Vec<_> = (0..11).map(|_| decode(read())).collect();
                    (task, present, fields)
                };
                let (a, ap, af) = take();
                let (b, bp, bf) = take();
                (same_request(&a, &b, &af, &bf, ap, bp) as i64).to_string()
            }
            "E" => encode(&escape_close_tag(&decode(read()), &decode(read())).into_string().unwrap()),
            "C" => {
                let limit = read().parse().unwrap();
                let text = decode(read());
                format!("{},{}", utf16_units(&text), encode(&text[..cut_byte(&text, limit) as usize]))
            }
            "A" => {
                let steer = read() == "1";
                let blocks: Vec<_> = words.map(decode).collect();
                encode(&delivery_text("head", &blocks, steer, "steer-tail").into_string().unwrap())
            }
            _ => panic!("unexpected fixture: {}", $kind),
        }
    }};
}

macro_rules! measure {
    ($port:ident, $cell:ident, $text:ident) => {{
        let start = Instant::now();
        if $cell == "M" {
            for i in 0..1_000_000 {
                let x = black_box(i);
                black_box($port::retry_source(x & 1 != 0, x & 2 != 0, x & 4 != 0, true,
                                              x & 8 != 0, true, x & 16 != 0, true));
            }
        } else {
            for _ in 0..100 { black_box($port::escape_close_tag(black_box(&$text), black_box("delivery"))); }
        }
        start.elapsed().as_nanos()
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "cases" {
        for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
            let input = line.split('\t').next().unwrap();
            let mut a = input.split('|');
            let mut b = a.clone();
            let kind = a.next().unwrap();
            b.next();
            println!("{}\t{}", cases!(hand, a, kind), cases!(sol, b, kind));
        }
    } else {
        let rounds: usize = args[2].parse().unwrap();
        let cell = &args[3];
        let text = "x".repeat(50_000) + "</delivery";
        let text = text.repeat(4);
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..rounds {
            if i % 2 == 0 {
                a.push(measure!(hand, cell, text));
                b.push(measure!(sol, cell, text));
            } else {
                b.push(measure!(sol, cell, text));
                a.push(measure!(hand, cell, text));
            }
        }
        a.sort_unstable();
        b.sort_unstable();
        println!("{} {}", a[rounds / 2], b[rounds / 2]);
    }
}
