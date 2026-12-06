#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    REQUESTS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, size) };
        if !new_ptr.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        new_ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(hex: &str) -> Vec<u8> {
    fn digit(b: u8) -> u8 {
        match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            _ => panic!("invalid hex digit"),
        }
    }
    assert_eq!(hex.len() % 2, 0);
    hex.as_bytes().chunks_exact(2).map(|p| digit(p[0]) * 16 + digit(p[1])).collect()
}

trait TextBytes {
    fn bytes_for_hex(&self) -> &[u8];
}

impl TextBytes for String {
    fn bytes_for_hex(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl TextBytes for solution::pruv_owned::PruvOwned<u8> {
    fn bytes_for_hex(&self) -> &[u8] { self.as_slice() }
}

fn encode(text: &impl TextBytes) -> String {
    use std::fmt::Write;
    let bytes = text.bytes_for_hex();
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

macro_rules! evaluate {
    ($lane:ident, $fields:expr) => {{
        let fields = $fields;
        let number = |i: usize| fields[i].parse::<i64>().unwrap();
        let flag = |i: usize| number(i) != 0;
        let text = |i: usize| String::from_utf8(decode(fields[i])).unwrap();
        match fields[0] {
            "id" => {
                let text = text(2);
                format!("{} {} {} {}", u8::from($lane::uuid_ok(&text)),
                    u8::from($lane::incoming_name_ok(&text)),
                    $lane::board_id_code(&text, flag(1), false),
                    $lane::board_id_code(&text, flag(1), true))
            }
            "cards" => {
                let text = text(2);
                format!("{} {}", $lane::card_ids_code(&text, flag(1)),
                    encode(&$lane::card_ids_dedup(&text)))
            }
            "cards_bad" => $lane::card_ids_code(&text(2), flag(1)).to_string(),
            "name" => {
                let text = text(2);
                format!("{} {}", $lane::name_code(&text, flag(1)), encode(&$lane::name_clean(&text)))
            }
            "geo" => $lane::geometry_code(number(2), number(3), number(4), number(5), flag(1)).to_string(),
            "head" => {
                let head = decode(fields[1]);
                format!("{} {} {}", $lane::png_width(&head), $lane::png_height(&head),
                    u8::from($lane::is_webp(&head)))
            }
            "thumb" => u8::from($lane::thumb_ok(&decode(fields[4]), number(3), flag(1), flag(2))).to_string(),
            "limits" => format!("{} {}",
                u8::from($lane::image_limits_ok(number(1), number(2), number(3))),
                u8::from($lane::attach_limits_ok(number(1), number(2), number(3)))),
            other => panic!("unknown case {other}"),
        }
    }};
}

fn measure<T>(calls: usize, mut call: impl FnMut() -> T) {
    let live = LIVE.load(Relaxed);
    let requests = REQUESTS.load(Relaxed);
    PEAK.store(live, Relaxed);
    let start = Instant::now();
    for _ in 0..calls {
        black_box(call());
    }
    let ns = start.elapsed().as_nanos() as f64 / calls as f64;
    let count = REQUESTS.load(Relaxed) - requests;
    let peak = PEAK.load(Relaxed) - live;
    // The parent supplies wait4's peak RSS when the OS lacks /proc.
    let kib = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| {
        status.lines().find_map(|line| {
            line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse::<usize>().ok()
        })
    }).unwrap_or(0);
    println!("{ns:.3} {kib} {count} {peak}");
}

macro_rules! smoke {
    ($lane:ident, $cell:expr) => {
        match $cell {
            "card_ids_dedup-L" => {
                let ids = (0..500).map(|i| format!("{:08x}-89ab-cdef-0123-456789abcdef", i % 250))
                    .collect::<Vec<_>>().join("\n");
                measure(4_000, || $lane::card_ids_dedup(black_box(ids.as_str())));
            }
            "name_clean-M" => {
                let name = " \t".to_owned() + &"é漢😀A\0b\u{2000}".repeat(50);
                measure(200_000, || $lane::name_clean(black_box(name.as_str())));
            }
            "png_width-tiny" => {
                let mut head = [0u8; 33];
                head[..24].copy_from_slice(&[
                    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82,
                    0, 0, 7, 128, 0, 0, 4, 56,
                ]);
                measure(2_000_000, || $lane::png_width(black_box(head.as_slice())));
            }
            "uuid_ok-tiny" => {
                let id = "01234567-89ab-cdef-0123-456789abcdef";
                measure(2_000_000, || $lane::uuid_ok(black_box(id)));
            }
            other => panic!("unknown smoke cell {other}"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if let [_, mode, lane, cell] = args.as_slice() {
        assert_eq!(mode, "bench");
        match lane.as_str() {
            "hand" => smoke!(hand, cell.as_str()),
            "pruv" => smoke!(solution, cell.as_str()),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('\t').collect();
        println!("{}|{}", evaluate!(hand, &fields), evaluate!(solution, &fields));
    }
}
