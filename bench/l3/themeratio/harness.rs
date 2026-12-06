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

fn float(fields: &mut std::str::SplitWhitespace<'_>) -> f64 {
    let token = fields.next().unwrap();
    if token == "nan" {
        return f64::NAN;
    }
    f64::from_bits(u64::from_str_radix(token, 16).unwrap())
}

fn bits(value: f64) -> String {
    if value.is_nan() { "nan".into() } else { format!("{:016x}", value.to_bits()) }
}

fn read_color(fields: &mut std::str::SplitWhitespace<'_>) -> hand::Rgba {
    hand::Rgba { r: float(fields), g: float(fields), b: float(fields), a: float(fields) }
}

fn read_surface(fields: &mut std::str::SplitWhitespace<'_>) -> hand::Surface {
    hand::Surface { lo: read_color(fields), hi: read_color(fields) }
}

fn read_image(fields: &mut std::str::SplitWhitespace<'_>) -> hand::ImageLayer {
    let opacity = float(fields);
    let partial = fields.next().unwrap() == "1";
    let range = if fields.clone().next() == Some("-") {
        fields.next();
        None
    } else {
        Some(hand::GrayRange { min: float(fields), max: float(fields) })
    };
    hand::ImageLayer { opacity, range, partial }
}

fn color(c: hand::Rgba) -> String {
    [c.r, c.g, c.b, c.a].map(bits).join(" ")
}

fn surface(s: hand::Surface) -> String {
    format!("{} {}", color(s.lo), color(s.hi))
}

fn to_color(c: hand::Rgba) -> port::Rgba {
    port::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }
}

fn from_color(c: port::Rgba) -> hand::Rgba {
    hand::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }
}

fn to_surface(s: hand::Surface) -> port::Surface {
    port::Surface { lo: to_color(s.lo), hi: to_color(s.hi) }
}

#[cfg(full_port)]
fn to_layer(i: hand::ImageLayer) -> port::ImageLayer {
    port::ImageLayer {
        opacity: i.opacity,
        range: i.range.map(|r| port::GrayRange { min: r.min, max: r.max }),
        partial: i.partial,
    }
}

#[cfg(not(full_port))]
fn to_layer(i: hand::ImageLayer) -> port::ImageParts {
    let range = i.range.unwrap_or(hand::GrayRange { min: 0.0, max: 0.0 });
    port::ImageParts {
        opacity: i.opacity,
        min: range.min,
        max: range.max,
        has_range: i.range.is_some(),
        partial: i.partial,
    }
}

fn parse_port(kind: &str, text: &str) -> String {
    #[cfg(full_port)]
    {
        let result = if kind == "css" { port::parse_css_color_text(text) } else { port::parse_canvas_rgb(text) };
        result.map_or_else(|| "-".into(), |c| color(from_color(c)))
    }
    #[cfg(not(full_port))]
    {
        let _ = (kind, text);
        "~".into()
    }
}

fn image_port(kind: &str, base: hand::Surface, image: hand::ImageLayer) -> String {
    let layer = to_layer(image);
    #[cfg(full_port)]
    let (over, single, target) = (port::over_image, port::single_image_surface, port::target_surface);
    #[cfg(not(full_port))]
    let (over, single, target) = (port::over_image_parts, port::single_image_surface_parts, port::target_surface_parts);
    let result = match kind {
        "over" => over(to_surface(base), layer),
        "single" => single(to_color(base.lo), layer),
        _ => target(to_color(base.lo), layer),
    };
    surface(hand::Surface { lo: from_color(result.lo), hi: from_color(result.hi) })
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        let (hand, port) = match kind {
            "css" | "canvas" => {
                let text = decode(fields.next().unwrap());
                let parsed = if kind == "css" {
                    hand::parse_css_color_text(&text)
                } else {
                    hand::parse_canvas_rgb(&text)
                };
                (parsed.map_or_else(|| "-".into(), color), parse_port(kind, &text))
            }
            "over" | "single" | "target" => {
                let base = if kind == "over" {
                    read_surface(&mut fields)
                } else {
                    let area = read_color(&mut fields);
                    hand::Surface { lo: area, hi: area }
                };
                let layer = read_image(&mut fields);
                let result = match kind {
                    "over" => hand::over_image(base, layer),
                    "single" => hand::single_image_surface(base.lo, layer),
                    _ => hand::target_surface(base.lo, layer),
                };
                (surface(result), image_port(kind, base, layer))
            }
            "ratio" => {
                let ink = read_color(&mut fields);
                (bits(hand::worst_ratio(ink, read_surface(&mut fields))), "~".into())
            }
            "worst" => {
                let ink = read_color(&mut fields);
                let mut surfaces = Vec::new();
                while fields.clone().next().is_some() {
                    surfaces.push(read_surface(&mut fields));
                }
                (bits(hand::worst_of(ink, surfaces)), "~".into())
            }
            "round" => {
                let value = float(&mut fields);
                (bits(hand::round2(value)), bits(port::round2(value)))
            }
            _ => panic!("unknown case {kind}"),
        };
        assert!(fields.next().is_none());
        writeln!(out, "{hand}|{port}").unwrap();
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
        #[cfg(full_port)]
        "parse_css_color_text" => {
            let colors: Vec<_> = (0..10_000).map(|i| format!("color(srgb .{i:04} .2 .5 / .8)")).collect();
            if lane == "hand" {
                measure(|| for text in &colors {
                    black_box(hand::parse_css_color_text(black_box(text)));
                });
            } else {
                measure(|| for text in &colors {
                    black_box(port::parse_css_color_text(black_box(text)));
                });
            }
        }
        "over_image" => {
            let rgba = |x| hand::Rgba { r: x, g: x, b: x, a: 1.0 };
            let layers = (0..10_000).map(|i| {
                let base = hand::Surface { lo: rgba((i % 100) as f64), hi: rgba(220.0) };
                let image = hand::ImageLayer { opacity: 0.7, range: None, partial: i % 2 == 0 };
                (base, image)
            });
            if lane == "hand" {
                let layers: Vec<_> = layers.collect();
                measure(|| for &(base, image) in &layers {
                    black_box(hand::over_image(black_box(base), black_box(image)));
                });
            } else {
                let layers: Vec<_> = layers.map(|(s, i)| (to_surface(s), to_layer(i))).collect();
                #[cfg(full_port)]
                let over = port::over_image;
                #[cfg(not(full_port))]
                let over = port::over_image_parts;
                measure(|| for &(base, image) in &layers {
                    black_box(over(black_box(base), black_box(image)));
                });
            }
        }
        "round2" => {
            if lane == "hand" {
                measure(|| for i in 0..2_000_000 {
                    black_box(hand::round2(black_box(f64::from(i) / 127.0)));
                });
            } else {
                measure(|| for i in 0..2_000_000 {
                    black_box(port::round2(black_box(f64::from(i) / 127.0)));
                });
            }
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
