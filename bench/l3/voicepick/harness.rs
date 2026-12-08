#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let updated = System.realloc(ptr, layout, size);
        if !updated.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        updated
    }
}

#[global_allocator]
static ALLOC: Meter = Meter;

fn decode(token: &str) -> String {
    assert!(token.starts_with('x'));
    let hex = &token[1..];
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in text.bytes() {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}


#[cfg(not(pruv_llvm))]
fn port_index(value: Option<usize>) -> Option<usize> { value }
#[cfg(pruv_llvm)]
fn port_index(value: port::pruv_elements::PruvOption<usize>) -> Option<usize> {
    match value { port::pruv_elements::PruvOption::Some(i) => Some(i), port::pruv_elements::PruvOption::None => None }
}

#[cfg(not(pruv_llvm))]
type PortVoices = Vec<port::Voice>;
#[cfg(pruv_llvm)]
type PortVoices = port::pruv_owned::PruvOwned<port::pruv_elements::Voice>;

#[cfg(not(pruv_llvm))]
fn port_voices(voices: &[hand::Voice]) -> PortVoices {
    voices.iter().map(|v| port::Voice {
        uri: v.uri.clone(), name: v.name.clone(), lang: v.lang.clone(), default: v.default,
    }).collect()
}

#[cfg(pruv_llvm)]
fn port_voices(voices: &[hand::Voice]) -> PortVoices {
    use port::pruv_owned::PruvOwned;
    let mut result = PruvOwned::with_capacity(voices.len());
    for voice in voices {
        result.push(port::pruv_elements::Voice {
            uri: PruvOwned::from_slice(voice.uri.as_bytes()),
            name: PruvOwned::from_slice(voice.name.as_bytes()),
            lang: PruvOwned::from_slice(voice.lang.as_bytes()),
            default: voice.default,
        });
    }
    result
}

fn parts(values: Vec<String>) -> String {
    values.iter().map(|value| encode(value)).collect::<Vec<_>>().join(",")
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        match fields.next().unwrap() {
            "pick" => {
                let setting = decode(fields.next().unwrap());
                let sentence = decode(fields.next().unwrap());
                let mut voices = Vec::new();
                while let Some(uri) = fields.next() {
                    voices.push(hand::Voice {
                        uri: decode(uri),
                        name: decode(fields.next().unwrap()),
                        lang: decode(fields.next().unwrap()),
                        default: fields.next().unwrap() == "1",
                    });
                }
                let hand = hand::pick_voice(&voices, &setting, &sentence);
                let port = port_index(port::pick_voice(&port_voices(&voices), &setting, &sentence));
                let index = |value: Option<usize>| value.map_or("-".into(), |i| i.to_string());
                writeln!(out, "{}|{}", index(hand), index(port)).unwrap();
            }
            "split" => {
                let max = fields.next().unwrap().parse().unwrap();
                let text = decode(fields.next().unwrap());
                writeln!(out, "{}|{}", parts(hand::split_long(&text, max)),
                    parts(port::split_long(&text, max))).unwrap();
            }
            "keep" => {
                let text = decode(fields.next().unwrap());
                writeln!(out, "{}|{}", hand::keep_piece(&text), port::keep_piece(&text)).unwrap();
            }
            other => panic!("unknown case {other}"),
        }
        assert!(fields.next().is_none());
    }
}

fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    let start = Instant::now();
    work();
    let elapsed = start.elapsed().as_nanos();
    let calls = CALLS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {calls} {peak}");
}


fn perf(lane: &str, cell: &str) {
    match cell {
        "split_long" => {
            let text = "x한".repeat(262144);
            let split = if lane == "hand" { hand::split_long } else { port::split_long };
            measure(|| for _ in 0..30 { black_box(split(black_box(&text), 200)); });
        }
        "pick_voice" => {
            let voices: Vec<_> = (0..300).map(|i| hand::Voice {
                uri: i.to_string(),
                name: if i % 3 == 0 { "Albert" } else { "Natural" }.into(),
                lang: ["ko_KR", "en-US", "fr"][i % 3].into(),
                default: i % 100 == 0,
            }).collect();
            let sentences = ["한글", "English", "123"];
            if lane == "hand" {
                measure(|| for i in 0..20_000 {
                    black_box(hand::pick_voice(black_box(&voices), "auto", black_box(sentences[i % 3])));
                });
            } else {
                let voices = port_voices(&voices);
                measure(|| for i in 0..20_000 {
                    black_box(port::pick_voice(black_box(&voices), "auto", black_box(sentences[i % 3])));
                });
            }
        }
        "keep_piece" => {
            let keep = if lane == "hand" { hand::keep_piece } else { port::keep_piece };
            measure(|| for _ in 0..2_000_000 { black_box(keep(black_box("  한! "))); });
        }
        _ => panic!("unknown cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => cases(),
        [_, mode, lane, cell] if mode == "perf" => perf(lane, cell),
        _ => panic!("expected perf <hand|pruv> <cell>"),
    }
}
