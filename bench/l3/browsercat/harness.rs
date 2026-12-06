#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

// Constant record text is owned by the host and indexed by platform and row.
const MAC: &[(&str, &str)] = &[
    ("chrome", "Chrome"),
    ("edge", "Microsoft Edge"),
    ("brave", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("opera", "Opera"),
    ("chromium", "Chromium"),
    ("arc", "Arc"),
    ("whale", "Whale"),
];
const LINUX: &[(&str, &str)] = &[
    ("chrome", "Chrome"),
    ("chrome-flatpak", "Chrome"),
    ("edge", "Microsoft Edge"),
    ("edge-flatpak", "Microsoft Edge"),
    ("brave", "Brave"),
    ("brave-snap", "Brave"),
    ("brave-flatpak", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("vivaldi-flatpak", "Vivaldi"),
    ("opera", "Opera"),
    ("opera-snap", "Opera"),
    ("chromium", "Chromium"),
    ("chromium-snap", "Chromium"),
    ("chromium-flatpak", "Chromium"),
    ("whale", "Whale"),
];
const WIN: &[(&str, &str)] = &[
    ("chrome", "Chrome"),
    ("edge", "Microsoft Edge"),
    ("brave", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("chromium", "Chromium"),
    ("whale", "Whale"),
    ("arc", "Arc"),
    ("opera", "Opera"),
    ("opera-gx", "Opera GX"),
];
const BRAND_COUNT: i64 = 7;

fn unhex(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    String::from_utf8((0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn hex(out: &mut String, s: &str) {
    assert!(!s.is_empty(), "empty root");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
}

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut fields = $line.split_whitespace();
        if fields.next() == Some("T") {
            let i = fields.next().unwrap().parse().unwrap();
            let brand = fields.next().unwrap().parse().unwrap();
            let k = fields.next().unwrap().parse().unwrap();
            format!("{}|{}|{}|{}", i64::from($m::mac_has_account(i)), $m::linux_brand(i),
                    $m::secret_app_count(brand), $m::secret_app(brand, k))
        } else {
            let platform = fields.next().unwrap().parse().unwrap();
            let home = unhex(fields.next().unwrap());
            let local = unhex(fields.next().unwrap());
            let roaming = unhex(fields.next().unwrap());
            let xdg = unhex(fields.next().unwrap());
            let roots = $m::chromium_roots(platform, &home, &local, &roaming, &xdg);
            let firefox = $m::firefox_roots(platform, &home, &roaming, &xdg);
            let count = $m::candidate_count(platform);
            let firefox_count = $m::firefox_count(platform);
            let host = match platform {
                0 => MAC,
                1 => LINUX,
                2 => WIN,
                _ => &[],
            };
            assert_eq!(count as usize, roots.len());
            assert_eq!(host.len(), roots.len());
            assert_eq!(firefox_count as usize, firefox.len());
            let mut out = format!("{count}|{firefox_count}|");
            for (i, root) in firefox.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                hex(&mut out, root);
            }
            for (i, ((id, label), root)) in host.iter().zip(roots.iter()).enumerate() {
                write!(out, "|{id}|{label}|").unwrap();
                hex(&mut out, root);
                if platform == 0 {
                    let account = i64::from($m::mac_has_account(i as i64));
                    write!(out, "|{label} Safe Storage|{account}").unwrap();
                }
                if platform == 1 {
                    let brand = $m::linux_brand(i as i64);
                    assert!((0..BRAND_COUNT).contains(&brand));
                    // The host uses the brand code to select the KWallet names.
                    write!(out, "|{brand}|{brand}|").unwrap();
                    for k in 0..$m::secret_app_count(brand) {
                        if k > 0 {
                            out.push(',');
                        }
                        write!(out, "{}", $m::secret_app(brand, k)).unwrap();
                    }
                }
            }
            out
        }
    }};
}

macro_rules! workload {
    ($m:ident, $platform:expr, $firefox:expr, $homes:expr) => {{
        let mut sum = 0;
        for home in $homes {
            let home = black_box(home.as_str());
            let roots = if $firefox {
                $m::firefox_roots($platform, home, "", "")
            } else {
                $m::chromium_roots($platform, home, "", "", "")
            };
            sum += black_box(&roots).iter().map(|root| root.len()).sum::<usize>();
        }
        sum
    }};
}

fn sample(run: impl FnOnce() -> usize) -> (u128, u64, usize) {
    let count = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    let checksum = black_box(run());
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - count, checksum)
}

fn perf(rounds: usize, calls: usize) {
    for (name, platform, firefox) in [("chromium_linux", 1, false), ("chromium_win32", 2, false), ("firefox_linux", 1, true)] {
        let homes: Vec<_> = (0..calls).map(|i| match (platform, i % 3) {
            (2, 0) => format!(r"C:\Users\me{i}"),
            (2, 1) => format!(r"\\server\share\폴더{i}\"),
            _ => format!("/home/u{i}/./nested/.."),
        }).collect();
        let hand = || workload!(hand, platform, firefox, &homes);
        let pruv = || workload!(sol, platform, firefox, &homes);
        assert_eq!(black_box(hand()), black_box(pruv()));
        let mut hands = Vec::with_capacity(rounds);
        let mut pruvs = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(hand), sample(pruv))
            } else {
                let p = sample(pruv);
                (sample(hand), p)
            };
            assert_eq!(h.2, p.2);
            hands.push(h);
            pruvs.push(p);
        }
        hands.sort_unstable();
        pruvs.sort_unstable();
        let (ht, ha, _) = hands[rounds / 2];
        let (pt, pa, _) = pruvs[rounds / 2];
        println!("{name} calls={calls} hand_ns={ht} pruv_ns={pt} ratio={:.3} allocs(hand/pruv)={ha}/{pa}",
                 pt as f64 / ht.max(1) as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
