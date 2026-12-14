#![allow(dead_code, unused_imports, unused_variables, unused_macros)]
#[path = "@sol@"] mod sol;
#[path = "@hand@"] mod hand;

use serde_json::{json, Value};
use std::{hint::black_box, io::{self, BufRead}, time::Instant};

fn unhex(c: &Value) -> Vec<u8> {
    let h = c["hex"].as_str().unwrap();
    (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i+2],16).unwrap()).collect()
}

// Keep JSON, conversions and reference comparisons outside the timed interval.
fn time<T>(mut f: impl FnMut() -> T, n: usize) -> u128 {
    let start = Instant::now();
    for _ in 0..n { black_box(f()); }
    start.elapsed().as_nanos() / n as u128
}
macro_rules! bench {
    ($enabled:expr, $n:expr, $a:expr, $b:expr) => {
        if $enabled {
            let mut samples = Vec::new();
            for i in 0..11 {
                let (a,b);
                if i%2==0 { a=time(||$a,$n); b=time(||$b,$n); }
                else { b=time(||$b,$n); a=time(||$a,$n); }
                samples.push((a,b));
            }
            samples.sort_by_key(|x| x.0);
            let a = samples[5].0;
            samples.sort_by_key(|x| x.1);
            eprintln!("{} hand {} ns, Pruv {} ns",stringify!($a),a,samples[5].1);
        }
    };
}

fn main() {
    for line in io::stdin().lock().lines() {
        let c: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let big = c["big"] == true && std::env::var_os("TIMING").is_some();
        #[cfg(decode)] {
            let d=unhex(&c);
            let ks=include_bytes!("@ks@");
            bench!(big, 4, hand::decode_bytes(black_box(&d),ks),sol::decode_bytes(black_box(&d),ks));
            macro_rules! run { ($m:ident) => {{
                let decoded=$m::decode_bytes(&d,ks);
                let enc=["utf-8","utf-16le","utf-16be","cp949"][decoded.encoding as usize];
                json!([{"text":decoded.text,"encoding":enc},$m::looks_binary(&d)])
            }}}
            println!("{}",json!([run!(hand),run!(sol)]));
        }
        #[cfg(zip)] {
            let d = unhex(&c);
            bench!(big,100,hand::zip_total(black_box(&d)),sol::zip_total(black_box(&d)));
            macro_rules! run { ($m:ident) => {
                match $m::zip_total(&d) {
                    $m::Total::Invalid => Value::Null,
                    $m::Total::Unbounded => json!("Infinity"),
                    $m::Total::Bytes(n) => json!(n),
                }
            }}
            println!("{}",json!([run!(hand),run!(sol)]));
        }
    }
}
