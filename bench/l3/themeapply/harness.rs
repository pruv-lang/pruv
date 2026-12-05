#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(text: impl AsRef<[u8]>) -> String {
    let text = text.as_ref();
    if text.is_empty() { return "-".to_owned(); }
    let mut hex = String::with_capacity(2 * text.len());
    for byte in text { write!(hex, "{byte:02x}").unwrap(); }
    hex
}

trait ResultBytes {
    fn result_bytes(&self) -> &[u8];
}

impl ResultBytes for String {
    fn result_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(llvm)]
impl ResultBytes for sol::pruv_owned::PruvOwned<u8> {
    fn result_bytes(&self) -> &[u8] { self.as_slice() }
}

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn text(&mut self) -> String { decode(self.word()) }
    fn list<T>(&mut self, read: fn(&mut Self) -> T) -> Vec<T> {
        let count = self.num();
        (0..count).map(|_| read(self)).collect()
    }
}

fn exercise<T>(iters: usize, mut call: impl FnMut() -> T, encode: impl FnOnce(T) -> String) -> String {
    if iters == 0 { return encode(call()); }
    let start = Instant::now();
    for _ in 0..iters { black_box(call()); }
    (start.elapsed().as_nanos() as f64 / iters as f64).to_string()
}

macro_rules! lane {
    ($module:ident, $runner:ident) => {
        fn $runner(line: &str, iters: usize) -> String {
            use $module as port;
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "parse_color" => {
                    let text = input.text();
                    exercise(iters, || port::parse_color(black_box(&text)),
                             |c| format!("{} {} {} {} {}", u8::from(c.ok), c.r, c.g, c.b, c.a))
                }
                "css_value" => {
                    let (row, kind, text, integer) = (input.num(), input.num(), input.text(), input.num());
                    let (start, count) = (input.num(), input.num());
                    let local = input.list(Input::flag);
                    let names = input.list(Input::text);
                    encode(port::css_value(row, kind, &text, integer, start, count, &local, &names).result_bytes())
                }
                "terminal_font" => {
                    let (kind, start, count) = (input.num(), input.num(), input.num());
                    let local = input.list(Input::flag);
                    let names = input.list(Input::text);
                    match port::terminal_font(kind, start, count, &local, &names) {
                        Some(text) => encode(format!("+{text}")),
                        None => "-".to_owned(),
                    }
                }
                "asset_url" => {
                    let (kind, name, id, web) = (input.num(), input.text(), input.text(), input.flag());
                    exercise(iters, || port::asset_url(black_box(kind), black_box(&name),
                        black_box(&id), black_box(web)), |text| encode(text.result_bytes()))
                }
                "theme_vars" => {
                    let keys = input.list(Input::text);
                    let layers = input.list(Input::num);
                    let kinds = input.list(Input::num);
                    let texts = input.list(Input::text);
                    let ints = input.list(Input::num);
                    let starts = input.list(Input::num);
                    let counts = input.list(Input::num);
                    let local = input.list(Input::flag);
                    let names = input.list(Input::text);
                    let images = input.list(Input::text);
                    let opacity = input.list(Input::text);
                    let fit = input.list(Input::num);
                    let position = input.list(Input::text);
                    let blur = input.list(Input::text);
                    let (id, scheme, web) = (input.text(), input.num(), input.flag());
                    exercise(iters, || port::theme_vars(black_box(&keys), &layers, &kinds, &texts, &ints,
                        &starts, &counts, &local, &names, &images, &opacity, &fit, &position, &blur,
                        &id, scheme, web), |result: Vec<String>| {
                            if result.is_empty() { "-".to_owned() }
                            else { result.iter().map(|text| encode(text)).collect::<Vec<_>>().join(" ") }
                        })
                }
                "is_apply_var" => u8::from(port::is_apply_var(&input.text())).to_string(),
                "theme_attrs" => port::theme_attrs(input.flag(), input.flag(), input.flag(), input.flag(),
                    input.flag(), input.flag(), input.flag(), input.flag(), input.flag()).to_string(),
                "color_key" => {
                    let keys = input.list(Input::text);
                    let jsons = input.list(Input::text);
                    encode(port::color_key(&keys, &jsons).result_bytes())
                }
                "icon_set_code" => port::icon_set_code(input.flag(), &input.text()).to_string(),
                "icon_scale_present" => u8::from(port::icon_scale_present(input.flag(), input.flag())).to_string(),
                op => panic!("unknown operation: {op}"),
            }
        }
    }
}

lane!(hand, hand_case);
lane!(sol, pruv_case);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        let lane = if args[1] == "hand" { hand_case } else { pruv_case };
        let iters = args[2].parse().unwrap();
        for line in io::stdin().lock().lines() { println!("{}", lane(&line.unwrap(), iters)); }
    } else {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            println!("{}|{}", hand_case(&line, 0), pruv_case(&line, 0));
        }
    }
}
