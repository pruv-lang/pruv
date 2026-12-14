#![allow(
    unused_parens,
    dead_code,
    unused_imports,
    unused_variables,
    unused_macros
)]
#[path = "@hand@"]
mod hand;
#[path = "@sol@"]
mod sol;

use serde_json::{json, Value};
use std::{
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(c: &Value) -> Vec<u8> {
    let h = c["hex"].as_str().unwrap();
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
        .collect()
}

// Keep JSON, conversions and reference comparisons outside the timed interval.
fn time<T>(mut f: impl FnMut() -> T, n: usize) -> u128 {
    let start = Instant::now();
    for _ in 0..n {
        black_box(f());
    }
    start.elapsed().as_nanos() / n as u128
}
macro_rules! bench {
    ($enabled:expr, $n:expr, $a:expr, $b:expr) => {
        if $enabled {
            match std::env::var("DOC_BENCH").unwrap().as_str() {
                "hand" => {
                    black_box($a);
                }
                "pruv" => {
                    black_box($b);
                }
                "pairs" => {
                    black_box($a);
                    black_box($b);
                    let mut pairs = Vec::with_capacity(21);
                    for i in 0..21 {
                        let (a, b);
                        if i % 2 == 0 {
                            a = time(|| $a, $n);
                            b = time(|| $b, $n);
                        } else {
                            b = time(|| $b, $n);
                            a = time(|| $a, $n);
                        }
                        pairs.push((a, b));
                    }
                    println!("{}", json!(pairs));
                }
                _ => panic!("invalid DOC_BENCH"),
            }
            continue;
        }
    };
}

#[cfg(archive)]
#[path = "@search@"]
mod search;
#[cfg(archive)]
#[macro_use]
#[path = "@archive@"]
mod archive_test;
fn main() {
    for line in io::stdin().lock().lines() {
        let c: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let big = c["big"] == true && std::env::var_os("DOC_BENCH").is_some();
        #[cfg(decode)]
        {
            let d = unhex(&c);
            let ks = include_bytes!("@ks@");
            bench!(
                big,
                4,
                hand::decode_bytes(black_box(&d), ks),
                sol::decode_bytes(black_box(&d), ks)
            );
            macro_rules! run { ($m:ident, $decoded:expr) => {{
                let decoded=$decoded;
                let enc=["utf-8","utf-16le","utf-16be","cp949"][decoded.encoding as usize];
                json!([{"text":decoded.text,"encoding":enc},$m::looks_binary(&d)])
            }}}
            let decode = sol::pruv_bind_decode_bytes(&d, ks);
            println!("{}", json!([run!(hand, hand::decode_bytes(&d, ks)), run!(sol, decode())]));
        }
        #[cfg(chunker)]
        {
            let lines: Vec<String> = serde_json::from_value(c["lines"].clone()).unwrap();
            let s = lines.join("\n");
            let n = c["limit"].as_i64().unwrap();
            bench!(
                big,
                4,
                hand::split_text(black_box(&s), n),
                sol::split_text(black_box(&s), n)
            );
            macro_rules! run { ($m:ident) => {{
                use $m::Loc::*;
                let items=lines.iter().enumerate().map(|(i,t)|$m::Item{n:3*i+2,text:t.clone()}).collect::<Vec<_>>();
                let ocr=(c["ocr"]==true).then_some($m::Ocr{confidence:57.5,blurry:true});
                let show=|drafts:Vec<$m::Draft>| drafts.into_iter().map(|d|{
                    let loc=match d.loc{
                        Page(page)=>json!({"kind":"page","page":page}),
                        Image=>json!({"kind":"image"}),
                        Lines(a,b)=>json!({"kind":"lines","from":a,"to":b}),
                        Block(a,b)=>json!({"kind":"block","from":a,"to":b}),
                    };
                    let mut v=json!({"loc":loc,"text":d.text});
                    if let Some(o)=d.ocr{v["ocr"]=json!({"confidence":o.confidence,"blurry":o.blurry});}
                    v
                }).collect::<Vec<_>>();
                json!([$m::split_text(&s,n),show($m::chunk_page(7,&s,n,ocr)),show($m::chunk_image(&s,n,ocr)),
                    show($m::chunk_lines(&lines,n)),show($m::chunk_blocks(&items,n))])
            }}}
            println!("{}", json!([run!(hand), run!(sol)]));
        }
        #[cfg(search)]
        {
            let texts: Vec<String> = serde_json::from_value(c["texts"].clone()).unwrap();
            let q = c["query"].as_str().unwrap();
            bench!(
                big,
                1,
                hand::build_index(black_box(&texts)),
                sol::build_index(black_box(&texts))
            );
            let legacy = c["legacy"].as_str().unwrap();
            macro_rules! run {
                ($m:ident) => {{
                    let index = $m::build(&texts);
                    let scores = $m::score_index(&index, q)
                        .iter()
                        .map(|s| (s.cell, s.score))
                        .collect::<Vec<_>>();
                    let combined = $m::search(&texts, q).into_iter().map(|s| (s.cell, s.score)).collect::<Vec<_>>();
                    assert_eq!(scores, combined);
                    json!([
                        $m::needs_code_point_index(legacy),
                        $m::tokenize(q),
                        $m::build_index(&texts),
                        scores
                    ])
                }};
            }
            println!("{}", json!([run!(hand), run!(sol)]));
        }
        #[cfg(png)]
        {
            let d = unhex(&c);
            let [w, h, k, n] = ["w", "h", "k", "cap"].map(|key| c[key].as_i64().unwrap());
            bench!(
                big,
                2,
                hand::encode_png(w, h, k, black_box(&d), n),
                sol::encode_png(w, h, k, black_box(&d), n)
            );
            let a = hand::encode_png(w, h, k, &d, n);
            let b = sol::encode_png(w, h, k, &d, n);
            assert_eq!(a, b);
            println!("{}", json!([hex(&a.unwrap_or_default()), hex(&b.unwrap_or_default())]));
        }
        #[cfg(archive)]
        {
            if big && c["op"] == "doc" {
                let h = archive_chunks!(hand, &c["data"]);
                let p = archive_chunks!(sol, &c["data"]);
                bench!(
                    true,
                    200,
                    hand::binary(black_box(&h)),
                    sol::binary(black_box(&p))
                );
            }
            let mut hand_result = archive_run!(hand, c, big);
            if c["op"] == "doc" {
                let meta = archive_test::hand_meta(&c, hand_result[0].as_i64().unwrap());
                hand_result.as_array_mut().unwrap().push(json!(meta));
            }
            println!("{}", json!([hand_result, archive_run!(sol, c, big)]));
        }
        #[cfg(zip)]
        {
            let d = unhex(&c);
            bench!(
                big,
                100,
                hand::zip_total(black_box(&d)),
                sol::zip_total(black_box(&d))
            );
            macro_rules! run {
                ($m:ident) => {
                    match $m::zip_total(&d) {
                        $m::Total::Invalid => Value::Null,
                        $m::Total::Unbounded => json!("Infinity"),
                        $m::Total::Bytes(n) => json!(n),
                    }
                };
            }
            println!("{}", json!([run!(hand), run!(sol)]));
        }
    }
}

fn hex(t: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(2 * t.len());
    for b in t {
        write!(out, "{b:02x}").unwrap()
    }
    out
}
