#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EH harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <m> <l>` times both lanes.
// @SOL@ is the compiled root.pruv, @HAND@ the hand Rust. The harness is the host: run.py has already parsed the JSON,
// the URLs (`new URL`) and checked the signatures (node:crypto), and passes flags, codes and texts (`x` + hex of the
// UTF-8 bytes); the harness calls the entries in the TS order, the same composition for both lanes (macro `lane!`).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::hint::black_box;
use std::time::Instant;

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);
impl<'a> Words<'a> {
    fn w(&mut self) -> &'a str { self.0.next().expect("short line") }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() != 0 }
    fn t(&mut self) -> String {
        let h = &self.w()[1..];
        String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
    }
}

// One asset value as the host read it.
#[derive(Clone, Default)]
struct Asset {
    is_obj: bool, url_str: bool, protocol: i64, has_user: bool, has_pass: bool, host: String, sha256: String, size: i64,
    size_ok: bool, build: String, bundle_kind: i64, exec_kind: i64,
}
fn asset(w: &mut Words) -> Asset {
    Asset {
        is_obj: w.b(), url_str: w.b(), protocol: w.i(), has_user: w.b(), has_pass: w.b(), host: w.t(), sha256: w.t(),
        size: w.i(), size_ok: w.b(), build: w.t(), bundle_kind: w.i(), exec_kind: w.i(),
    }
}
fn present(w: &mut Words) -> Option<Asset> { if w.b() { Some(asset(w)) } else { None } }

struct Changes { version_same: bool, kinds: Vec<i64>, ko: Vec<String>, en: Vec<String> }
fn changes(w: &mut Words) -> Changes {
    let version_same = w.b();
    let n = w.i();
    let (mut kinds, mut ko, mut en) = (vec![], vec![], vec![]);
    for _ in 0..n { kinds.push(w.i()); ko.push(w.t()); en.push(w.t()); }
    Changes { version_same, kinds, ko, en }
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m as m;

            pub fn asset_code(a: &Asset) -> i64 {
                let url_ok = a.url_str && m::allowed_url(a.protocol, a.has_user, a.has_pass, &a.host);
                m::asset_code(a.is_obj, url_ok, &a.sha256, a.size, a.size_ok, &a.build, a.bundle_kind, a.exec_kind)
            }

            // `<code>` for a refusal, `0:<changes kept>` for a feed that passes.
            pub fn feed(f: &[i64], key_id: &str, channel: &str, assets: &[Option<Asset>], server_kind: i64,
                        server: &[Option<Asset>], c: &Changes) -> String {
                let code = m::feed_code(f[0] != 0, f[1] != 0, key_id, f[2] != 0, f[3] != 0);
                if code != 0 { return code.to_string(); }
                let codes: Vec<i64> = assets.iter().map(|a| a.as_ref().map_or(0, asset_code)).collect();
                let server_codes: Vec<i64> = server.iter().map(|a| a.as_ref().map_or(0, asset_code)).collect();
                let code = m::info_code(f[4] != 0, f[5] != 0, channel, f[6], f[7] != 0, f[8] != 0, f[9] != 0, f[10] != 0,
                    f[11], f[12] != 0, f[13] != 0, &codes, server_kind, &server_codes);
                if code != 0 { return code.to_string(); }
                format!("0:{}", m::changes_ok(c.version_same, &c.kinds, &c.ko, &c.en) as i64)
            }
        }
    };
}
lane!(lane_hand, hand);
lane!(lane_sol, sol);

fn case(line: &str) -> String {
    let mut w = Words(line.split_ascii_whitespace());
    match w.w() {
        "U" => {
            let (p, u, s, h) = (w.i(), w.b(), w.b(), w.t());
            format!("{}|{}", hand::allowed_url(p, u, s, &h), sol::allowed_url(p, u, s, &h))
        }
        "A" => { let a = asset(&mut w); format!("{}|{}", lane_hand::asset_code(&a), lane_sol::asset_code(&a)) }
        "F" => {
            let json_ok = w.i(); let outer_ok = w.i(); let key_id = w.t(); let sig = w.i(); let payload = w.i();
            let is_obj = w.i(); let format_one = w.i(); let channel = w.t(); let release = w.i(); let release_ok = w.i();
            let version = w.i(); let published = w.i(); let notes = w.i(); let store = w.i(); let store_ok = w.i();
            let assets_obj = w.i();
            let assets: Vec<Option<Asset>> = (0..6).map(|_| present(&mut w)).collect();
            let server_kind = w.i();
            let server: Vec<Option<Asset>> = (0..3).map(|_| present(&mut w)).collect();
            let c = changes(&mut w);
            let f = [json_ok, outer_ok, sig, payload, is_obj, format_one, release, release_ok, version, published, notes,
                store, store_ok, assets_obj];
            format!("{}|{}", lane_hand::feed(&f, &key_id, &channel, &assets, server_kind, &server, &c),
                lane_sol::feed(&f, &key_id, &channel, &assets, server_kind, &server, &c))
        }
        "C" => {
            let c = changes(&mut w);
            format!("{}|{}", hand::changes_ok(c.version_same, &c.kinds, &c.ko, &c.en) as i64,
                sol::changes_ok(c.version_same, &c.kinds, &c.ko, &c.en) as i64)
        }
        "I" => { let t = w.t(); format!("{}|{}", hand::key_known(&t), sol::key_known(&t)) }
        "K" => {
            let (p, a) = (w.i(), w.i());
            format!("{},{},{}|{},{},{}", hand::platform_key(p, a), hand::link_key(p, a), hand::server_asset_key(p, a),
                sol::platform_key(p, a), sol::link_key(p, a), sol::server_asset_key(p, a))
        }
        "P" => {
            let (ch, has, known, cur, rel) = (w.t(), w.b(), w.b(), w.i(), w.i());
            format!("{}|{}", hand::pick_update(&ch, has, known, cur, rel), sol::pick_update(&ch, has, known, cur, rel))
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

// Smoke cells (loaded host): asset_code over 4 assets (valid, bad sha at the end, bad size, bad build), changes_ok over
// 30 items of mixed ASCII / Korean texts, pick_update over 4 inputs. Prints `<cell> <ns>` (median of rounds).
fn perf(rounds: usize, m: usize, l: usize) {
    let good = "0123456789abcdef".repeat(4);
    let bad_end = format!("{}G", &good[..63]);
    let shas = [good.clone(), bad_end, good.clone(), good.clone()];
    let sizes = [1048576i64, 1048576, 0, 1048576];
    let builds = ["2026.12.05-1", "2026.12.05-1", "2026.12.05-1", ""];
    let kinds: Vec<i64> = (0..30).map(|i| i % 4).collect();
    let ko: Vec<String> = (0..30).map(|i| format!("{i}번 고침: 대화 목록이 길 때 화면이 늦게 뜨던 문제를 고쳤다")).collect();
    let en: Vec<String> = (0..30).map(|i| format!("Fix {i}: the chat list no longer opens slowly when it is long")).collect();
    let chans = ["preview", "preview", "stable", "preview"];
    let mut cells: Vec<(String, Box<dyn Fn() -> f64>)> = vec![];
    {
        let (shas, builds) = (shas.clone(), builds);
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0i64;
            for i in 0..l {
                let k = i % 4;
                let s = black_box(shas[k].as_str());
                ok += if hand_lane { hand::asset_code(true, true, s, sizes[k], true, builds[k], 1, 0) }
                    else { sol::asset_code(true, true, s, sizes[k], true, builds[k], 1, 0) };
            }
            assert_eq!(ok, (l as i64 / 4) * 12);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("asset_code_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("asset_code_L_pruv".into(), Box::new(move || run(false))));
    }
    for (tag, n) in [("M", m), ("L", l)] {
        let (kinds, ko, en) = (kinds.clone(), ko.clone(), en.clone());
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0;
            for _ in 0..n {
                let r = if hand_lane { hand::changes_ok(true, black_box(&kinds), &ko, &en) }
                    else { sol::changes_ok(true, black_box(&kinds), &ko, &en) };
                ok += r as usize;
            }
            assert_eq!(ok, n);
            t.elapsed().as_nanos() as f64
        };
        cells.push((format!("changes_ok_{tag}_hand"), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push((format!("changes_ok_{tag}_pruv"), Box::new(move || run(false))));
    }
    {
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0;
            for i in 0..l {
                let k = i % 4;
                let ch = black_box(chans[k]);
                let r = if hand_lane { hand::pick_update(ch, true, true, 40 + k as i64, 42) }
                    else { sol::pick_update(ch, true, true, 40 + k as i64, 42) };
                ok += r as usize;
            }
            assert_eq!(ok, l / 2);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("pick_update_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("pick_update_L_pruv".into(), Box::new(move || run(false))));
    }
    let mut times: Vec<Vec<f64>> = vec![vec![]; cells.len()];
    for _ in 0..rounds {
        for (i, (_, f)) in cells.iter().enumerate() { times[i].push(f()); }
    }
    for (i, (name, _)) in cells.iter().enumerate() { println!("{name} {:.0}", median(times[i].clone())); }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let out: Vec<String> = text.lines().map(case).collect();
            println!("{}", out.join("\n"));
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <m> <l>"),
    }
}
