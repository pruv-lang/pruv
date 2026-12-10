#![allow(dead_code, unused_imports)]
// LMAP-BR harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes;
// `mem <M|L> <lane>` runs one lane once and prints its allocations and peak heap bytes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the owned text result
// type (`PruvText`) when the module has one. Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1; a text
// list is `-` or `k<hex>` items joined by `,`; a disk list is `<names>|<paths>`, formatted here from `Vec<DiskEntry>`.
// The host side of discoverMac (split the df output at '\n', diskutil info per mount, `diskutil info /`) and of
// discoverLinux (readdir / readlink / basename of the by-label links) is done here or by run.py, as Lair's host keeps it.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn lst<T: Text>(v: &[T]) -> String {
    if v.is_empty() { return "-".to_string(); }
    v.iter().map(|s| "k".to_string() + &s.text().iter().map(|b| format!("{b:02x}")).collect::<String>()).collect::<Vec<_>>().join(",")
}
fn s(t: &[u8]) -> &str { std::str::from_utf8(t).unwrap() }
fn disks(names: Vec<&str>, paths: Vec<&str>) -> String { format!("{}|{}", lst(&names), lst(&paths)) }
fn disks_hand(v: &[hand::DiskEntry]) -> String { disks(v.iter().map(|e| e.name.as_str()).collect(), v.iter().map(|e| e.path.as_str()).collect()) }
fn disks_pruv(v: &[sol::DiskEntry]) -> String { disks(v.iter().map(|e| e.name.as_str()).collect(), v.iter().map(|e| e.path.as_str()).collect()) }

// the discoverMac loop on the host: per df line, the port's df match, then the mount filter, the diskutil info of the
// mount ('' when absent: `info ?? ''`), keep, name
fn mac_hand(df: &str, mounts: &[String], infos: &[String], sys: &str) -> (Vec<String>, Vec<String>) {
    let (mut n, mut p) = (Vec::new(), Vec::new());
    for line in df.split('\n') {
        let Some(m) = hand::mac_df_mount(line) else { continue };
        if !hand::mac_wanted(&m) { continue; }
        let info = mounts.iter().rposition(|x| *x == m).map(|i| infos[i].as_str()).unwrap_or("");
        if !hand::mac_keep(&m, info) { continue; }
        n.push(hand::mac_name(&m, info, sys));
        p.push(m);
    }
    (n, p)
}
fn mac_pruv(df: &str, mounts: &[String], infos: &[String], sys: &str) -> (Vec<String>, Vec<String>) {
    let (mut n, mut p) = (Vec::new(), Vec::new());
    for line in df.split('\n') {
        let Some(m) = sol::mac_df_mount(line) else { continue };
        let m = s(m.as_bytes()).to_string();
        if !sol::mac_wanted(&m) { continue; }
        let info = mounts.iter().rposition(|x| *x == m).map(|i| infos[i].as_str()).unwrap_or("");
        if !sol::mac_keep(&m, info) { continue; }
        n.push(s(sol::mac_name(&m, info, sys).text()).to_string());
        p.push(m);
    }
    (n, p)
}

// S path | F fs | T | U value | B value | X text labels targets | M df mounts infos sys | W output
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "S" => {
            let v = unhex(w[1]);
            ((hand::skip_mount(&v) as u8).to_string(), (sol::skip_mount(&v) as u8).to_string())
        }
        "F" => {
            let v = unhex(w[1]);
            ((hand::skip_fs(&v) as u8).to_string(), (sol::skip_fs(&v) as u8).to_string())
        }
        "T" => {
            let mut hv: Vec<String> = (0..hand::skip_fs_count()).map(|i| hx(hand::skip_fs_entry(i).as_bytes())).collect();
            for i in [usize::MAX, hand::skip_fs_count()] { if !hand::skip_fs_entry(i).is_empty() { hv.push("past".into()); } }
            let mut pv: Vec<String> = (0..sol::skip_fs_count()).map(|i| hx(sol::skip_fs_entry(i).text())).collect();
            for i in [usize::MAX, sol::skip_fs_count()] { if !sol::skip_fs_entry(i).text().is_empty() { pv.push("past".into()); } }
            (format!("{}|{}", hv.join(","), hand::skip_fs_count()), format!("{}|{}", pv.join(","), sol::skip_fs_count()))
        }
        "U" => {
            let v = unhex(w[1]);
            (hx(hand::unescape_mount(&v).as_bytes()), hx(sol::unescape_mount(&v).text()))
        }
        "B" => {
            let v = unhex(w[1]);
            (hx(hand::unescape_label(&v).as_bytes()), hx(sol::unescape_label(&v).text()))
        }
        "X" => {
            let (t, ln, lt) = (unhex(w[1]), names(w[2]), names(w[3]));
            (disks_hand(&hand::discover_linux(&t, &ln, &lt)), disks_pruv(&sol::discover_linux(&t, &ln, &lt)))
        }
        "M" => {
            let (df, mounts, infos, sys) = (unhex(w[1]), names(w[2]), names(w[3]), unhex(w[4]));
            let (hn, hp) = mac_hand(&df, &mounts, &infos, &sys);
            let (pn, pp) = mac_pruv(&df, &mounts, &infos, &sys);
            (format!("{}|{}", lst(&hn), lst(&hp)), format!("{}|{}", lst(&pn), lst(&pp)))
        }
        "W" => {
            let o = unhex(w[1]);
            (disks_hand(&hand::discover_windows(&o)), disks_pruv(&sol::discover_windows(&o)))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(st: &mut u64) -> u64 { *st ^= *st << 13; *st ^= *st >> 7; *st ^= *st << 17; *st }

// `n` lines of /proc/self/mounts as a desktop Linux shows them: /dev disks (some escaped, some repeated as bind
// mounts), loop / snap / tmpfs / cgroup lines; and `labels` by-label names with their targets (host basenames)
fn mounts_text(n: usize, labels: usize) -> (String, Vec<String>, Vec<String>) {
    let mut st: u64 = 0x9E3779B97F4A7C15;
    let mut t = String::new();
    for i in 0..n {
        let r = xs(&mut st);
        let line = match r % 8 {
            0 => format!("/dev/sd{}{} /mnt/disk{} ext4 rw,relatime 0 0", (b'a' + (i % 26) as u8) as char, i / 26, i),
            1 => format!("/dev/nvme0n1p{} /run/media/ann/USB\\040DISK{} vfat rw,nosuid,nodev 0 0", i, i),
            2 => format!("/dev/loop{} /snap/core22/{} squashfs ro,nodev,relatime 0 0", i, i),
            3 => "tmpfs /run/user/1000 tmpfs rw,nosuid,nodev,relatime,size=1617004k,mode=700 0 0".to_string(),
            4 => "cgroup2 /sys/fs/cgroup cgroup2 rw,nosuid,nodev,noexec,relatime 0 0".to_string(),
            5 => format!("/dev/sd{}{} /home/ann/\\352\\270\\200{} btrfs rw,subvol=/@home 0 0", (b'a' + (i % 26) as u8) as char, i / 26, i),
            6 => format!("/dev/mapper/vg-data{} /srv/data{} xfs rw,noatime 0 0", i, i),
            _ => "/dev/sda1 / ext4 rw,relatime,errors=remount-ro 0 0".to_string(),
        };
        t.push_str(&line);
        t.push('\n');
    }
    let ln: Vec<String> = (0..labels).map(|i| format!("DATA\\x20DISK{i}")).collect();
    let lt: Vec<String> = (0..labels).map(|i| format!("sd{}{}", (b'a' + (i % 26) as u8) as char, i / 26)).collect();
    (t, ln, lt)
}

fn mount_value(n: usize) -> String {
    let parts = ["/media/", "ann", "\\040", "My", "\\011", "Disk", "\\134", "x", "\\303\\251", "y"];
    let mut st: u64 = 0xD1B54A32D192ED03;
    let mut v = String::new();
    while v.len() < n { v.push_str(parts[(xs(&mut st) % parts.len() as u64) as usize]); }
    v.truncate(n - (n.min(v.len()) - n.min(v.len())));
    while v.len() > n { v.pop(); }
    v
}

fn paths(n: usize) -> Vec<String> {
    let pool = ["/", "/home", "/run", "/run/media/ann/USB", "/run/user/1000", "/boot/efi", "/var/lib/docker/overlay2/x",
                "/snap/core22/1380", "/mnt/data", "/sys/fs/cgroup", "/proc", "/dev/shm", "/media/ann/disk", "/srv/backup"];
    let mut st: u64 = 0xC0FFEE;
    (0..n).map(|i| if n == 1 { "/run/media/ann/USB".to_string() } else { format!("{}/{}", pool[(xs(&mut st) % pool.len() as u64) as usize], i) }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// M: 30 mounts lines (no labels), a 64 B mount value, 1 path (each 1000 times per round).
// L: 10,000 mounts lines with 2,000 labels, a 64 KB mount value, 10,000 paths (each once per round).
fn perf(rounds: usize, cell: &str, only: Option<&str>) {
    let m = cell == "M";
    let (text, ln, lt) = if m { mounts_text(30, 0) } else { mounts_text(10_000, 2_000) };
    let value = mount_value(if m { 64 } else { 64 * 1024 });
    let ps = paths(if m { 1 } else { 10_000 });
    let reps = if m { 1000usize } else { 1 };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("linux_hand", Box::new(|| (0..reps).map(|_| hand::discover_linux(black_box(&text), &ln, &lt).len() as u64).sum())),
        ("linux_pruv", Box::new(|| (0..reps).map(|_| sol::discover_linux(black_box(&text), &ln, &lt).len() as u64).sum())),
        ("unesc_hand", Box::new(|| (0..reps).map(|_| hand::unescape_mount(black_box(&value)).len() as u64).sum())),
        ("unesc_pruv", Box::new(|| (0..reps).map(|_| sol::unescape_mount(black_box(&value)).text().len() as u64).sum())),
        ("skip_hand", Box::new(|| (0..reps).map(|_| ps.iter().map(|p| hand::skip_mount(black_box(p)) as u64).sum::<u64>()).sum())),
        ("skip_pruv", Box::new(|| (0..reps).map(|_| ps.iter().map(|p| sol::skip_mount(black_box(p)) as u64).sum::<u64>()).sum())),
    ];
    if let Some(name) = only {
        let f = &lanes.iter().find(|l| l.0 == name).unwrap().1;
        let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        black_box(f());
        println!("{{\"allocs\":{},\"peak_bytes\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
        return;
    }
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], None),
        "mem" => perf(0, &args[2], Some(&args[3])),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
