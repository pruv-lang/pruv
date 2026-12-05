use std::{env, fs, hint::black_box, time::Instant};

#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

fn hex(text: &str) -> String {
    if text.is_empty() { return "~".into(); }
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

// LLVM returns an owned byte buffer through its generated ABI.
trait IntoText {
    fn into_text(self) -> String;
}
impl IntoText for String {
    fn into_text(self) -> String { self }
}
#[cfg(llvm)]
impl IntoText for pruv::pruv_owned::PruvOwned<u8> {
    fn into_text(self) -> String { self.into_string().expect("Pruv UTF-8 output") }
}

struct Words<'a>(std::str::SplitWhitespace<'a>);
impl Words<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String {
        let token = self.0.next().unwrap();
        if token == "~" { return String::new(); }
        let bytes = (0..token.len()).step_by(2)
            .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> {
        let count = self.int();
        (0..count).map(|_| self.text()).collect()
    }
}

macro_rules! lane {
    ($name:ident, $port:ident) => {
        fn $name(line: &str) -> String {
            use $port::*;
            let mut w = Words(line.split_whitespace());
            let mut parts: Vec<String> = Vec::new();
            macro_rules! num { ($x:expr) => { parts.push(($x as i64).to_string()) }; }
            macro_rules! txt { ($x:expr) => { parts.push(hex($x)) }; }
            match w.0.next().unwrap() {
                "limits" => for n in [title_limit(), native_limit(), native_task_limit(),
                    native_result_limit(), native_error_limit(), detail_limit(), live_interval()] { num!(n); },
                "terminal" => num!(native_terminal(w.int())),
                "scan" => {
                    let s = w.text();
                    let range = title_cut_range(&s);
                    let built = title(&s).into_text();
                    let mut sliced = s[range.start as usize..range.end as usize].to_string();
                    if range.cut { sliced.push('…'); }
                    assert_eq!(built, sliced);
                    let head = head_len(&s) as usize;
                    let tail = tail_start(&s) as usize;
                    txt!(&built);
                    txt!(&s[..head]);
                    txt!(&s[tail..]);
                    num!(head < s.len());
                    num!(tail > 0);
                    num!(text_entry_needs_detail(&s));
                }
                "tables" => {
                    let key = w.text();
                    num!(status_code(&key, w.flag()));
                    num!(plan_mark_code(&key));
                }
                "accept" => num!(agent_accept(w.flag(), &w.text(), w.flag(), w.int())),
                "agent" => num!(agent_next(w.flag(), w.int(), w.int(), w.int(), w.flag())),
                "truncated" => num!(result_truncated_patch(w.flag(), w.flag())),
                "content" => {
                    let count = w.int();
                    let mut has_text = Vec::new();
                    let mut texts = Vec::new();
                    let mut has_type = Vec::new();
                    let mut types = Vec::new();
                    for _ in 0..count {
                        has_text.push(w.flag());
                        texts.push(w.text());
                        has_type.push(w.flag());
                        types.push(w.text());
                    }
                    txt!(&content_text(&has_text, &texts, &has_type, &types).into_text());
                }
                "web" => {
                    let kind = w.text();
                    let action = w.text();
                    let value = w.text();
                    let first = w.text();
                    let url = w.text();
                    let pattern = w.text();
                    let failed = w.flag();
                    let n = w.int();
                    let mut urls = Vec::new();
                    let mut masks = Vec::new();
                    for _ in 0..n {
                        let result_url = w.text();
                        masks.push(web_result_mask(&result_url, &w.text(), &w.text()));
                        urls.push(result_url);
                    }
                    let kind = web_kind(&kind, !value.is_empty());
                    num!(kind);
                    if web_has_event(kind, &url) {
                        let source = if kind == 1 { web_query_source(&action, &value, &first) } else { 0 };
                        let query = match source {
                            1 => &action, 2 => &value, 3 => &first,
                            _ if web_has_pattern(kind, &pattern) => &pattern,
                            _ => "",
                        };
                        let count = web_result_count(&urls);
                        num!(source);
                        num!(web_status(failed, count, kind));
                        txt!(&query[..web_cut(query) as usize]);
                        num!(count);
                        for mask in masks { num!(mask); }
                    } else {
                        num!(0); num!(0); txt!(""); num!(0);
                        for _ in masks { num!(0); }
                    }
                }
                "message" => {
                    let id = w.text();
                    let phase = w.text();
                    let text = w.text();
                    let draft = w.text();
                    let done = w.flag();
                    let count = w.int();
                    let accepted = item_accept(&id);
                    let eligible = commentary_phase(&phase);
                    let body = if accepted && eligible { message_body(&text, &draft, done).into_text() } else { String::new() };
                    num!(accepted);
                    num!(eligible);
                    num!(message_source(done, &text, &draft));
                    txt!(&body[..head_len(&body) as usize]);
                    num!(if body.is_empty() { 0 } else { item_body_status(done) });
                    num!(accepted && eligible && draft_replace(done, &body, &draft, count));
                }
                "reasoning" => {
                    let done = w.flag();
                    let final_parts = w.strings();
                    let collected = w.strings();
                    let source = reasoning_source(done, final_parts.len() as i64);
                    let body = reasoning_body(if source == 1 { &final_parts } else { &collected }).into_text();
                    num!(source);
                    txt!(&title(&body).into_text());
                    txt!(if text_entry_needs_detail(&body) { &body[..head_len(&body) as usize] } else { "" });
                    num!(if body.is_empty() { 0 } else { item_body_status(done) });
                }
                "command" => {
                    let done = w.flag();
                    let command = w.text();
                    let aggregate = w.flag();
                    let aggregated_output = w.text();
                    let collected = w.flag();
                    let collected_output = w.text();
                    let count = w.int();
                    let mut kinds = Vec::new();
                    let mut has_commands = Vec::new();
                    let mut commands = Vec::new();
                    for _ in 0..count {
                        kinds.push(w.int());
                        has_commands.push(w.flag());
                        commands.push(w.text());
                    }
                    let shown_source = command_shown_source(&has_commands);
                    let shown = if shown_source == 1 { command_join(&commands).into_text() } else { command };
                    let output_source = command_output_source(done, aggregate, collected);
                    let output = match output_source { 1 => &aggregated_output, 2 => &collected_output, _ => "" };
                    num!(shown_source);
                    txt!(&shown);
                    txt!(&title(&shown).into_text());
                    num!(command_cut(&shown));
                    num!(command_action(&kinds));
                    num!(command_search_precondition(&kinds));
                    num!(output_source);
                    txt!(&output[tail_start(output) as usize..]);
                }
                operation => panic!("Unknown operation {operation}"),
            }
            assert!(w.0.next().is_none(), "{line}");
            parts.join(" ")
        }
    };
}
lane!(hand_case, hand);
lane!(pruv_case, pruv);

macro_rules! measure {
    ($port:ident, $cell:expr) => {{
        let start = Instant::now();
        match $cell {
            "agent_next" => for i in 0..1_000_000 {
                black_box($port::agent_next(black_box(i % 6 != 0), i % 11, i % 7 + 1, i % 8, i % 2 == 0));
            },
            "title_cut_range" => for i in 0..100_000 {
                let text = [" # **progress**", "    \r\n # bilingual 中文\nnext", "😀 …"][i % 3];
                black_box($port::title_cut_range(black_box(text)));
            },
            "web_kind" => for i in 0..1_000_000 {
                let kind = ["search", "openPage", "open_page", "findInPage", "find_in_page", "", "unknown"][i % 7];
                black_box($port::web_kind(black_box(kind), i % 2 == 0));
            },
            _ => panic!("Unknown cell"),
        }
        start.elapsed().as_nanos()
    }};
}

fn main() {
    let args: Vec<_> = env::args().collect();
    if args[1] == "cases" {
        for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let input = line.split('\t').next().unwrap();
            println!("{}\t{}", hand_case(input), pruv_case(input));
        }
    } else {
        let rounds: usize = args[2].parse().unwrap();
        let mut hand = Vec::new();
        let mut pruv = Vec::new();
        for round in 0..rounds {
            if round % 2 == 0 {
                hand.push(measure!(hand, args[3].as_str()));
                pruv.push(measure!(pruv, args[3].as_str()));
            } else {
                pruv.push(measure!(pruv, args[3].as_str()));
                hand.push(measure!(hand, args[3].as_str()));
            }
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        println!("{} {}", hand[rounds / 2], pruv[rounds / 2]);
    }
}
