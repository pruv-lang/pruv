#![allow(dead_code, unused_imports)]
// `<rounds> <n>`: times hand and Pruv probe() over n keys, prints one JSON line per lane.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::hint::black_box;
use std::time::Instant;

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (rounds, n): (usize, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let keys: Vec<String> = (0..n).map(|i| format!("key-{:08x}", i.wrapping_mul(2654435761) as u32)).collect();
    let k = &keys;
    let lanes: [(&str, &dyn Fn() -> i64); 2] = [
        ("hand", &|| hand::probe(black_box(k))),
        ("pruv", &|| sol::probe(black_box(k))),
    ];
    let want = hand::probe(k);
    for (lane, f) in lanes.iter() {
        assert_eq!(f(), want, "{lane} differs");
        let ts: Vec<u128> = (0..rounds).map(|_| { let t = Instant::now(); black_box(f()); t.elapsed().as_nanos() }).collect();
        println!("{{\"lane\":\"{lane}\",\"n\":{n},\"median_ns\":{},\"check\":{want}}}", median(ts));
    }
}
