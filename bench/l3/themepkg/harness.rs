#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(field: &str) -> Vec<u8> {
    if field == "-" { return Vec::new(); }
    let chunks = field.as_bytes().chunks_exact(2);
    assert!(chunks.remainder().is_empty());
    chunks.map(|chunk| u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 16).unwrap()).collect()
}
fn string(field: &str) -> String { String::from_utf8(decode(field)).unwrap() }
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}
fn role<R: std::fmt::Debug>(value: Option<R>) -> String {
    value.map_or_else(|| "None".into(), |role| format!("{role:?}"))
}
fn built(local: &[Vec<u8>], tail: &[u8]) -> String {
    let mut out = String::from("Ok");
    for bytes in local.iter().map(Vec::as_slice).chain(std::iter::once(tail)) {
        write!(out, ",{}", hex(bytes)).unwrap();
    }
    out
}

#[cfg(llvm)]
use sol::pruv_elements::{FileRow as PruvFileRow, ZipSource as PruvZipSource, ZipEntry as PruvZipEntry};
#[cfg(all(not(llvm), not(hand_only)))]
use sol::{FileRow as PruvFileRow, ZipSource as PruvZipSource, ZipEntry as PruvZipEntry};

#[cfg(llvm)]
type Records<T> = sol::pruv_owned::PruvOwned<T>;
#[cfg(all(not(llvm), not(hand_only)))]
type Records<T> = Vec<T>;

#[cfg(llvm)]
fn native_string(s: &str) -> sol::pruv_owned::PruvOwned<u8> { sol::pruv_owned::PruvOwned::from_str(s) }
#[cfg(all(not(llvm), not(hand_only)))]
fn native_string(s: &str) -> String { s.to_owned() }

#[cfg(not(hand_only))]
fn sources(items: &[hand::ZipSource]) -> Records<PruvZipSource> {
    let mut out = Records::with_capacity(items.len());
    for item in items {
        out.push(PruvZipSource { path: native_string(&item.path), bytes: item.bytes, crc: item.crc });
    }
    out
}
#[cfg(not(hand_only))]
fn rows(input: &[hand::FileRow]) -> Records<PruvFileRow> {
    let mut out = Records::with_capacity(input.len());
    for row in input {
        out.push(PruvFileRow { path: native_string(&row.path), bytes: row.bytes, sha256: native_string(&row.sha256) });
    }
    out
}
#[cfg(not(hand_only))]
fn read_pruv(data: &[u8]) -> Result<Records<PruvZipEntry>, sol::Failure> {
    if let Some(error) = sol::zip_failure(data) { return Err(error); }
    let ranges = sol::zip_ranges(data);
    let mut ranges = ranges.as_slice().to_vec();
    ranges.sort_by_key(|range| range.start);
    if ranges.windows(2).any(|pair| pair[1].start < pair[0].end) { return Err(sol::Failure::BadZip); }
    Ok(sol::zip_entries(data))
}
#[cfg(not(hand_only))]
fn build_pruv(input: &Records<PruvZipSource>, items: &[hand::ZipSource]) -> Result<hand::ZipParts, sol::Failure> {
    if let Some(error) = sol::build_failure(input) { return Err(error); }
    let tail = sol::build_tail(input);
    let mut local = Vec::new();
    for item in items { local.push(sol::local_header(&item.path, item.bytes, item.crc)); }
    Ok(hand::ZipParts { local, tail })
}
#[cfg(llvm)]
fn zip_labels(entry: &PruvZipEntry) -> (&[u8], &'static str, &'static str) {
    use sol::pruv_elements::{Role, Method};
    let role = match entry.role {
        Role::Manifest => "Manifest", Role::Image => "Image", Role::Font => "Font",
        Role::FontNotice => "FontNotice", Role::Icons => "Icons", Role::IconNotice => "IconNotice",
        Role::Signature => "Signature",
    };
    let method = match entry.method { Method::Stored => "Stored", Method::Deflate => "Deflate" };
    (entry.path.as_slice(), role, method)
}

fn case(line: &str) -> (String, String) {
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    macro_rules! lanes {
        ($hand:expr, $pruv:expr) => {{
            let left = $hand;
            #[cfg(not(hand_only))]
            let right = $pruv;
            #[cfg(hand_only)]
            let right = left.clone();
            (left, right)
        }};
    }
    match fields[0] {
        "role" => { let p = string(fields[1]); lanes!(role(hand::package_role(&p)), role(sol::package_role(&p))) }
        "crc" => {
            let previous = fields[1].parse().unwrap();
            let data = decode(fields[2]);
            lanes!(hand::crc32(&data, previous).to_string(), sol::crc32(&data, previous).to_string())
        }
        "version" => {
            let package = fields[1].parse().unwrap();
            let theme = fields[2].parse().unwrap();
            lanes!(format!("{:?}", hand::version_verdict(package, theme)),
                format!("{:?}", sol::version_verdict(package, theme)))
        }
        "notice" => {
            let id = string(fields[2]);
            let font = fields[1] == "font";
            if !font && id.is_empty() { return ("-".into(), "-".into()); }
            lanes!(
                hex(hand::notice_path(if font { hand::NoticeKind::Font } else { hand::NoticeKind::Icon }, &id).as_bytes()),
                {
                    let out = sol::notice_path(if font { sol::NoticeKind::Font } else { sol::NoticeKind::Icon }, &id);
                    #[cfg(llvm)]
                    { hex(out.as_slice()) }
                    #[cfg(not(llvm))]
                    { hex(out.as_bytes()) }
                }
            )
        }
        "files" => {
            let input: Vec<_> = fields[1..].chunks_exact(3).map(|row| hand::FileRow {
                path: string(row[0]), bytes: row[1].parse().unwrap(), sha256: string(row[2]),
            }).collect();
            lanes!(format!("{:?}", hand::check_files(&input)), format!("{:?}", sol::check_files(&rows(&input))))
        }
        "build" => {
            let input: Vec<_> = fields[1..].chunks_exact(3).map(|row| hand::ZipSource {
                path: string(row[0]), bytes: row[1].parse().unwrap(), crc: row[2].parse().unwrap(),
            }).collect();
            lanes!(
                hand::build_zip(&input).map_or_else(|err| format!("{err:?}"), |parts| built(&parts.local, &parts.tail)),
                build_pruv(&sources(&input), &input).map_or_else(|err| format!("{err:?}"), |parts| built(&parts.local, &parts.tail))
            )
        }
        "read" | "readsize" => {
            let data = if fields[0] == "read" { decode(fields[1]) } else { vec![0; fields[1].parse().unwrap()] };
            lanes!(
                hand::read_zip(&data).map_or_else(|err| format!("{err:?}"), |entries| {
                    let mut out = String::from("Ok");
                    for e in entries {
                        write!(out, ",{}:{:?}:{:?}:{}:{}:{}:{}", hex(e.path.as_bytes()), e.role,
                            e.method, e.offset, e.compressed, e.bytes, e.crc).unwrap();
                    }
                    out
                }),
                read_pruv(&data).map_or_else(|err| format!("{err:?}"), |entries| {
                    let mut out = String::from("Ok");
                    for e in entries.as_slice() {
                        #[cfg(llvm)]
                        let (path, role, method) = zip_labels(e);
                        #[cfg(llvm)]
                        write!(out, ",{}:{role}:{method}:{}:{}:{}:{}", hex(path),
                            e.offset, e.compressed, e.bytes, e.crc).unwrap();
                        #[cfg(not(llvm))]
                        write!(out, ",{}:{:?}:{:?}:{}:{}:{}:{}", hex(e.path.as_bytes()), e.role,
                            e.method, e.offset, e.compressed, e.bytes, e.crc).unwrap();
                    }
                    out
                })
            )
        }
        op => panic!("unknown case operation {op}"),
    }
}

fn bench<T>(lane: &str, rounds: usize, n: usize, mut run: impl FnMut() -> T) {
    drop(black_box(run()));
    let mut times = Vec::with_capacity(rounds);
    let start_allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        drop(black_box(run()));
        times.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCS.load(Relaxed) - start_allocs;
    times.sort_unstable();
    println!("{{\"lane\":\"{lane}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{}}}",
        times[rounds / 2], allocations as f64 / rounds as f64);
}

fn perf(rounds: usize, n: usize, selected: Option<&str>) {
    assert!(rounds > 0);
    let count = (n / 6000 + 1).min(175);
    let items: Vec<_> = (0..count).map(|i| hand::ZipSource {
        path: format!("theme/images/p{i}.png"), bytes: 64, crc: 0,
    }).collect();
    let files: Vec<_> = items.iter().take(174).map(|item| hand::FileRow {
        path: item.path.clone(), bytes: i64::from(item.bytes), sha256: "a".repeat(64),
    }).collect();
    let archive = hand::build_zip(&items).unwrap();
    let mut data = Vec::new();
    for (header, item) in archive.local.iter().zip(&items) {
        data.extend(header);
        data.resize(data.len() + item.bytes as usize, 0);
    }
    data.extend(archive.tail);
    let bytes = vec![42u8; n];
    let paths = [
        "lairtheme.json", "theme/images/a.png", "theme/fonts/0123456789abcdef.woff2",
        "theme/fonts/0123456789abcdef.license.txt", "theme/icons/0123456789abcdef.json",
        "theme/icons-notices/0123456789abcdef.txt", "signatures/A/b.pem", "signatures/.hidden", "한",
    ];
    #[cfg(not(hand_only))]
    let (native_items, native_files) = (sources(&items), rows(&files));
    macro_rules! measure {
        ($lane:literal, $size:expr, $run:expr) => {
            if selected.is_none() || selected == Some($lane) { bench($lane, rounds, $size, $run); }
        };
    }
    measure!("crc32_hand", n, || hand::crc32(black_box(&bytes), 0));
    measure!("read_zip_hand", count, || hand::read_zip(black_box(&data)));
    measure!("build_zip_hand", count, || hand::build_zip(black_box(&items)));
    measure!("package_role_hand", paths.len(), || paths.map(|path| hand::package_role(black_box(path))));
    measure!("check_files_hand", files.len(), || hand::check_files(black_box(&files)));
    #[cfg(not(hand_only))]
    {
        measure!("crc32_pruv", n, || sol::crc32(black_box(&bytes), 0));
        measure!("read_zip_pruv", count, || read_pruv(black_box(&data)));
        measure!("build_zip_pruv", count, || build_pruv(black_box(&native_items), black_box(&items)));
        measure!("package_role_pruv", paths.len(), || paths.map(|path| sol::package_role(black_box(path))));
        measure!("check_files_pruv", files.len(), || sol::check_files(black_box(&native_files)));
        measure!("zip_failure_pruv", count, || sol::zip_failure(black_box(&data)));
        measure!("zip_entries_pruv", count, || sol::zip_entries(black_box(&data)));
        measure!("zip_ranges_pruv", count, || sol::zip_ranges(black_box(&data)));
        measure!("build_failure_pruv", count, || sol::build_failure(black_box(&native_items)));
        measure!("build_tail_pruv", count, || sol::build_tail(black_box(&native_items)));
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let (hand, pruv) = case(line);
                println!("{hand}|{pruv}");
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args.get(4).map(String::as_str)),
        mode => panic!("unknown mode {mode}"),
    }
}

