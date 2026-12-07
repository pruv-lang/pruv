#![allow(dead_code, unused_macros, unexpected_cfgs)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct CountingAllocator;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn decode(word: &str) -> String {
    String::from_utf8(word[1..].as_bytes().chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()).unwrap()
}

fn encode(text: &str) -> String {
    let mut out = String::from("x");
    for b in text.bytes() {
        use std::fmt::Write;
        write!(out, "{b:02x}").unwrap();
    }
    out
}

fn optional(text: Option<String>) -> String {
    text.as_deref().map(encode).unwrap_or_else(|| "-".into())
}

fn bit(mask: usize, index: usize) -> bool { mask & (1 << index) != 0 }

const CODES: [&str; 6] = ["Enter", "KeyR", "KeyC", "KeyC", "F2", "Delete"];
const PATHS: [&str; 12] = ["", "/", "/a", "a", "C:\\", "C:\\a", "a/b/", "a\\b/c", "/한글/😀", "🦀", "\\", "x:/file"];

macro_rules! shortcut {
    (hand, $row:expr) => { $row.shortcut };
    (rust, $row:expr) => { $row.has_shortcut.then_some($row.shortcut) };
    (llvm, $row:expr) => { $row.has_shortcut.then(|| match &$row.shortcut {
        elements::FileKey::OpenDefault => FileKey::OpenDefault,
        elements::FileKey::Reveal => FileKey::Reveal,
        elements::FileKey::CopyPath => FileKey::CopyPath,
        elements::FileKey::CopyRelative => FileKey::CopyRelative,
        elements::FileKey::Rename => FileKey::Rename,
        elements::FileKey::Trash => FileKey::Trash,
    }) };
}
macro_rules! slice {
    (llvm, $value:expr) => { $value.as_slice() };
    ($mode:ident, $value:expr) => { &$value };
}
macro_rules! editor_text {
    (llvm, $value:expr) => { sol::pruv_owned::PruvOwned::from_slice(($value).as_bytes()) };
    ($mode:ident, $value:expr) => { $value.to_owned() };
}
macro_rules! editor_str {
    (llvm, $value:expr) => { std::str::from_utf8($value.as_slice()).unwrap() };
    ($mode:ident, $value:expr) => { $value.as_str() };
}
macro_rules! editor_vec {
    (llvm, $len:expr) => { sol::pruv_owned::PruvOwned::with_capacity($len) };
    ($mode:ident, $len:expr) => { Vec::with_capacity($len) };
}

macro_rules! lane {
    ($lane:ident, $api:ident, $data:ident, $mode:ident) => {
        mod $lane {
            use super::*;
            use $api::{FileKey, Mods, RowKey, Spec, file_menu_rows, key_id_of, key_label,
                       memo_editors, row_key, terminal_folder};

            const KEYS: [FileKey; 6] = [FileKey::OpenDefault, FileKey::Reveal, FileKey::CopyPath,
                FileKey::CopyRelative, FileKey::Rename, FileKey::Trash];

            fn mods(mask: usize) -> Mods {
                Mods { meta: bit(mask, 0), ctrl: bit(mask, 1), alt: bit(mask, 2), shift: bit(mask, 3) }
            }

            fn spec(mask: usize) -> Spec {
                Spec {
                    has_preview: bit(mask, 0),
                    preview_blocked: bit(mask, 1),
                    has_open: bit(mask, 2),
                    dir: bit(mask, 3),
                    has_abs: bit(mask, 4),
                    has_rel: bit(mask, 5),
                    has_attach: bit(mask, 6),
                    attach_blocked: bit(mask, 7),
                    jump: bit(mask, 8),
                    has_rename: bit(mask, 9),
                    rename_blocked: bit(mask, 10),
                    has_trash: bit(mask, 11),
                    trash_blocked: bit(mask, 12),
                    keys: bit(mask, 13),
                }
            }

            pub fn answer(line: &str) -> String {
                let mut words = line.split_whitespace();
                let kind = words.next().unwrap();
                let mut next = || words.next().unwrap();
                match kind {
                    "K" => {
                        let code = decode(next());
                        let modifiers = next().parse().unwrap();
                        let mac = next() == "1";
                        let web = next() == "1";
                        key_id_of(&code, mods(modifiers), mac, web)
                            .map(|key| format!("{key:?}")).unwrap_or_else(|| "-".into())
                    }
                    "L" => {
                        let key = KEYS[next().parse::<usize>().unwrap()];
                        let mac = next() == "1";
                        optional(key_label(key, mac, next() == "1"))
                    }
                    "R" => {
                        let code = decode(next());
                        let modifiers = next().parse().unwrap();
                        let mac = next() == "1";
                        let web = next() == "1";
                        let composing = next() == "1";
                        let on_row = next() == "1";
                        let mask = next().parse().unwrap();
                        let id = key_id_of(&code, mods(modifiers), mac, web);
                        match row_key(composing, on_row, id, bit(mask, 0), bit(mask, 1),
                                      bit(mask, 2), bit(mask, 3), bit(mask, 4)) {
                            RowKey::Ignore => "Ignore".into(),
                            RowKey::Eat => "Eat".into(),
                            RowKey::Run(key) => format!("Run:{key:?}"),
                        }
                    }
                    "M" => {
                        let mask = next().parse().unwrap();
                        let abs = decode(next());
                        let name = decode(next());
                        let mac = next() == "1";
                        let web = next() == "1";
                        let blocked = next() == "1";
                        let rows = file_menu_rows(spec(mask), &abs, &name, mac, web, blocked);
                        slice!($mode, rows).iter().map(|row| {
                            let label = if row.enter_label { Some("Enter".into()) }
                                else { shortcut!($mode, row).and_then(|key| key_label(key, mac, web)) };
                            let group = match &row.group {
                                $data::Group::Open => "Open",
                                $data::Group::Copy => "Copy",
                                $data::Group::Edit => "Edit",
                            };
                            let item = match &row.item {
                                $data::Item::Preview => "Preview",
                                $data::Item::OpenDefault => "OpenDefault",
                                $data::Item::OpenWith => "OpenWith",
                                $data::Item::Reveal => "Reveal",
                                $data::Item::Terminal => "Terminal",
                                $data::Item::Attach => "Attach",
                                $data::Item::CopyPath => "CopyPath",
                                $data::Item::CopyRelative => "CopyRelative",
                                $data::Item::CopyName => "CopyName",
                                $data::Item::Jump => "Jump",
                                $data::Item::Rename => "Rename",
                                $data::Item::Trash => "Trash",
                            };
                            format!("{group}:{item}:{}:{}", optional(label), u8::from(row.disabled))
                        }).collect::<Vec<_>>().join(" ")
                    }
                    "T" => {
                        let has_abs = next() == "1";
                        let path = decode(next());
                        optional(terminal_folder(has_abs, &path, next() == "1"))
                    }
                    "E" => {
                        let has_last = next() == "1";
                        let last = decode(next());
                        let n: usize = next().parse().unwrap();
                        let mut list = editor_vec!($mode, n);
                        for _ in 0..n {
                            list.push($data::Editor {
                                id: editor_text!($mode, &decode(next())),
                                name: editor_text!($mode, &decode(next())),
                                line: next() == "1",
                            });
                        }
                        let out = memo_editors(list, has_last, &last);
                        slice!($mode, out).iter().map(|editor| {
                            format!("{}:{}:{}", encode(editor_str!($mode, editor.id)),
                                    encode(editor_str!($mode, editor.name)), u8::from(editor.line))
                        }).collect::<Vec<_>>().join(" ")
                    }
                    _ => panic!("unknown case kind {kind}"),
                }
            }

            pub fn perf(rounds: usize) {
                let lane = stringify!($mode);
                measure(lane, "keys", rounds, 1_000_000, |i| {
                    let mac = bit(i, 4);
                    let code = if mac && i / 64 % 6 == 5 { "Backspace" } else { CODES[i / 64 % 6] };
                    usize::from(key_id_of(black_box(code), mods(i), mac, bit(i, 5)).is_some())
                });
                measure(lane, "menu-S", rounds, 1 << 14, |i| {
                    file_menu_rows(spec(black_box(i)), PATHS[i % PATHS.len()], "파일", bit(i, 0),
                                   bit(i, 1), bit(i, 2)).len()
                });
                measure(lane, "terminal-S", rounds, 16_384, |i| {
                    terminal_folder(true, black_box(PATHS[i % PATHS.len()]), bit(i, 4))
                        .map_or(0, |path| path.len())
                });
                for (cell, sizes) in [("editors-S", &[0, 8, 32][..]), ("editors-M", &[0, 128, 512, 2000][..])] {
                    let mut samples = Vec::with_capacity(rounds);
                    for _ in 0..rounds {
                        let mut inputs = Vec::new();
                        for i in 0..120 {
                            let n = sizes[i % sizes.len()];
                            let mut list = editor_vec!($mode, n);
                            for j in 0..n {
                                let id = ["default", "code", "reveal", "vim", ""][j % 5];
                                list.push($data::Editor { id: editor_text!($mode, id),
                                    name: editor_text!($mode, "Editor"), line: bit(j, 0) });
                            }
                            inputs.push((list, bit(i, 2), ["code", "vim", ""][i % 3]));
                        }
                        let allocs = ALLOCS.load(Relaxed);
                        let start = Instant::now();
                        let checksum: usize = inputs.into_iter()
                            .map(|(list, present, last)| memo_editors(black_box(list), present, last).len()).sum();
                        samples.push((start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - allocs, checksum));
                    }
                    samples.sort_unstable();
                    let (ns, rust_allocs, check) = samples[rounds / 2];
                    println!("{lane} {cell} calls=120 ns={ns} rust_allocs={rust_allocs} check={}", black_box(check));
                }
            }
        }
    };
}

lane!(reference, hand, hand, hand);
#[cfg(all(not(hand_only), not(llvm)))]
lane!(port, sol, sol, rust);
#[cfg(all(not(hand_only), llvm))]
use sol::pruv_elements as elements;
#[cfg(all(not(hand_only), llvm))]
lane!(port, sol, elements, llvm);

fn measure(lane: &str, name: &str, rounds: usize, calls: usize, mut call: impl FnMut(usize) -> usize) {
    let mut timings = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let allocs = ALLOCS.load(Relaxed);
        let start = Instant::now();
        let check = (0..calls).map(|i| black_box(call(i))).sum::<usize>();
        timings.push((start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - allocs, check));
    }
    timings.sort_unstable();
    let (ns, rust_allocs, check) = timings[rounds / 2];
    println!("{lane} {name} calls={calls} ns={ns} rust_allocs={rust_allocs} check={check}");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds = args[2].parse().unwrap();
        reference::perf(rounds);
        #[cfg(not(hand_only))]
        port::perf(rounds);
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let answer = match args[1].as_str() {
            "hand" => reference::answer(&line),
            #[cfg(not(hand_only))]
            "pruv" => port::answer(&line),
            _ => panic!("unknown lane"),
        };
        println!("{answer}");
    }
}
