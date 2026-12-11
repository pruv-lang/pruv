#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Area, Fit, FontEntry, FontKind, Pos, Scene, SceneLayer, WindowVideo};

// One case per input line: `<expectedId or -> <hex>` (theme.json bytes). The answer line matches judge.mjs: the status,
// or `ok` with the ThemeFile fields; text that may hold anything travels hex-encoded.
fn bytes_of(t: &str) -> Vec<u8> {
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn rows(items: Vec<String>, sep: &str) -> String { if items.is_empty() { "-".to_string() } else { items.join(sep) } }
fn pos_name(p: Pos) -> &'static str {
    match p { Pos::Center => "center", Pos::Top => "top", Pos::Bottom => "bottom", Pos::Left => "left", Pos::Right => "right" }
}
fn fit_name(f: Fit) -> &'static str {
    match f { Fit::Cover => "cover", Fit::Contain => "contain", Fit::Tile => "tile", Fit::Center => "center" }
}
fn area_name(a: Area) -> &'static str {
    match a { Area::Window => "window", Area::Sidebar => "sidebar", Area::Chat => "chat", Area::Panel => "panel", Area::Target => "target" }
}
fn fonts_text(list: &[FontEntry]) -> String {
    let parts: Vec<String> = list.iter().map(|e| match e.kind { FontKind::Local => format!("l.{}", hex(&e.name)), FontKind::File => format!("f.{}", e.name) }).collect();
    format!("f:{}", parts.join("+"))
}
#[allow(clippy::too_many_arguments)]
fn bg_text(area: Area, image: Option<&str>, opacity: f64, fit: Fit, position: Pos, blur: f64,
           range: Option<(u8, u8)>, source: Option<&str>, video: Option<&WindowVideo>) -> String {
    format!("{},{},{},{},{},{},{},{},{}", area_name(area), image.unwrap_or("~"), bits(opacity), fit_name(fit), pos_name(position),
        bits(blur), range.map_or("~".to_string(), |(lo, hi)| format!("{lo}-{hi}")), source.unwrap_or("~"),
        video.map_or("~".to_string(), |v| format!("{}/{}/{}", hex(&v.file), hex(&v.name), v.bytes)))
}
fn scene_text(scene: Option<&Scene>) -> String {
    let Some(scene) = scene else { return "~".to_string() };
    let layer = match scene.layer { SceneLayer::Back => "back", SceneLayer::Front => "front" };
    let files = scene.files.iter().map(|f| format!("{}/{}/{}", hex(&f.path), hex(&f.file), f.bytes)).collect::<Vec<_>>();
    format!("{},{},{}", hex(&scene.entry), layer, files.join("+"))
}
#[allow(clippy::too_many_arguments)]
fn font_text(id: &str, file: &str, family: &str, weight: f64, style: &str, license: &str, source: &str, notice: Option<Option<&str>>) -> String {
    format!("{id},{file},{},{},{},{},{},{}", hex(family), bits(weight), hex(style), hex(license), hex(source),
        match notice { None => "!", Some(None) => "~", Some(Some(n)) => n })
}
fn license_name<L: std::fmt::Debug>(l: L) -> &'static str {
    match format!("{l:?}").as_str() {
        "Mit" => "MIT", "Isc" => "ISC", "Apache2" => "Apache-2.0", "Ofl11" => "OFL-1.1", "Cc0" => "CC0-1.0", "User" => "user", _ => "own",
    }
}

#[cfg(lane_hand)]
mod ty {
    use super::*;
    use sol::{Notice, ThemeParse, Value};
    fn map(m: &[(String, Value)]) -> String {
        rows(m.iter().map(|(k, v)| format!("{}={}", hex(k), match v {
            Value::Text(t) => format!("t:{}", hex(t)), Value::Num(x) => format!("n:{}", bits(*x)), Value::Fonts(f) => fonts_text(f),
        })).collect(), ";")
    }
    pub fn theme(input: &[u8], expected: &str) -> String {
        match sol::parse_theme_file(input, expected) {
            ThemeParse::Ready { value: t, warnings } => {
                let bgs = rows(t.backgrounds.iter().map(|(a, b)| bg_text(*a, b.bg.image.as_deref(), b.bg.opacity, b.bg.fit, b.bg.position,
                    b.bg.blur, b.range.map(|r| (r.lo, r.hi)), b.bg.source.as_deref(), b.bg.video.as_ref())).collect(), ";");
                let fonts = rows(t.fonts.iter().map(|(id, f)| font_text(id, &f.file, &f.family, f.weight, &f.style, &f.license, &f.source,
                    match &f.notice { Notice::Absent => None, Notice::Null => Some(None), Notice::Id(n) => Some(Some(n.as_str())) })).collect(), ";");
                let icons = match &t.icons {
                    None => "~".to_string(),
                    Some(i) => format!("{},{},{}", i.file, i.count, i.sources.iter().map(|s| format!("{}/{}/{}", license_name(s.license),
                        s.source.as_deref().map_or("~".to_string(), hex), s.notice.as_deref().unwrap_or("~"))).collect::<Vec<_>>().join("+")),
                };
                format!("ok {} {} {} {} {} {} {} {} {} {} {} {}", t.id, hex(&t.name), bits(t.revision), hex(&t.updated_at), map(&t.values), map(&t.light),
                    map(&t.dark), bgs, fonts, icons, scene_text(t.scene.as_ref()), hex(&warnings.join("\n")))
            }
            ThemeParse::FormatNewer => "format-newer".to_string(),
            ThemeParse::LoadFailed => "load-failed".to_string(),
        }
    }
    pub fn theme_size(input: &[u8]) -> usize {
        match sol::parse_theme_file(input, "") {
            ThemeParse::Ready { value: t, warnings } => t.values.len() + t.light.len() + t.dark.len() + t.backgrounds.len() * 3 + t.fonts.len() * 5
                + t.backgrounds.iter().filter(|(_, b)| b.bg.video.is_some()).count()
                + t.icons.map_or(0, |i| i.sources.len()) + t.scene.map_or(0, |s| s.files.len()) + warnings.len(),
            _ => 1,
        }
    }
}

#[cfg(not(lane_hand))]
mod ty {
    use super::*;
    use sol::{Notice, ThemeParse, Tok, Value};
    fn map(m: &[Tok]) -> String {
        rows(m.iter().map(|t| format!("{}={}", hex(&t.key), match &t.value {
            Value::Text(text) => format!("t:{}", hex(text)), Value::Num(n) => format!("n:{}", bits(*n)),
            Value::Fonts(fonts) => fonts_text(fonts),
        })).collect(), ";")
    }
    pub fn theme(input: &[u8], expected: &str) -> String {
        let t = match sol::parse_theme_file(input, expected) {
            ThemeParse::Ready(t) => t,
            ThemeParse::FormatNewer => return "format-newer".to_string(),
            ThemeParse::LoadFailed => return "load-failed".to_string(),
        };
        let bgs = rows(t.backgrounds.iter().map(|b| bg_text(b.area, b.image.as_deref(), b.opacity, b.fit, b.position, b.blur,
            b.range.as_ref().map(|r| (r.lo, r.hi)), b.source.as_deref(), b.video.as_ref()))
            .collect(), ";");
        let fonts = rows(t.fonts.iter().map(|f| font_text(&f.id, &f.file, &f.family, f.weight, &f.style, &f.license, &f.source,
            match &f.notice { Notice::Absent => None, Notice::Null => Some(None), Notice::Id(n) => Some(Some(n.as_str())) })).collect(), ";");
        let icons = match &t.icons {
            None => "~".to_string(),
            Some(i) => format!("{},{},{}", i.file, i.count, i.sources.iter().map(|s| format!("{}/{}/{}", license_name(s.license),
                s.source.as_deref().map_or("~".to_string(), hex), s.notice.as_deref().unwrap_or("~"))).collect::<Vec<_>>().join("+")),
        };
        format!("ok {} {} {} {} {} {} {} {} {} {} {} {}", t.id, hex(&t.name), bits(t.revision), hex(&t.updated_at), map(&t.values),
            map(&t.light), map(&t.dark), bgs, fonts, icons, scene_text(t.scene.as_ref()), hex(&t.warnings.join("\n")))
    }
    pub fn theme_size(input: &[u8]) -> usize {
        let ThemeParse::Ready(t) = sol::parse_theme_file(input, "") else { return 1 };
        t.values.len() + t.light.len() + t.dark.len() + t.backgrounds.len() * 3 + t.fonts.len() * 5
            + t.backgrounds.iter().filter(|b| b.video.is_some()).count()
            + t.icons.map_or(0, |i| i.sources.len()) + t.scene.map_or(0, |s| s.files.len()) + t.warnings.len()
    }
}

fn case(line: &str) -> String {
    let (expected, data) = line.split_once(' ').expect("case");
    ty::theme(&bytes_of(data), if expected == "-" { "" } else { expected })
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// A theme.json with every token set (both-scheme values, light and dark colors), four fonts used by the font rows,
// four backgrounds, a window video, an icon reference with three sources, and a scene.
// Unknown keys in the L cell each add one warning.
fn theme_doc(junk: usize) -> Vec<u8> {
    let tokens = include_str!("@TOKENS@");
    let mut values = String::new();
    let mut colors = String::new();
    for (k, line) in tokens.lines().enumerate() {
        let mut parts = line.split(' ');
        let (key, kind, scheme) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
        let v = match kind {
            "color" => format!("\"#{:02x}{:02x}{:02x}\"", 40 + k % 200, 30 + k % 150, 20 + k % 100),
            "length" => "\"4px\"".to_string(),
            "number" => "1".to_string(),
            "font" => format!("[{{\"file\":\"{:016x}\"}},{{\"local\":\" Noto Sans \"}}]", 0xf0 + k % 4),
            "filemap" => "\"pdf=book-open,zip=folder\"".to_string(),
            "enum" if key == "icons.fileLabel" => "\"on\"".to_string(),
            _ => "\"bold\"".to_string(),
        };
        let target = if scheme == "per" { &mut colors } else { &mut values };
        if !target.is_empty() { target.push(','); }
        write!(target, "\"{key}\":{v}").unwrap();
    }
    for k in 0..junk {
        write!(values, ",\"custom.token{k}\":\"#{:06x}\"", k).unwrap();
    }
    let mut fonts = String::new();
    for k in 0..4usize {
        if k > 0 { fonts.push(','); }
        write!(fonts, "\"{:016x}\":{{\"file\":\"{:016x}.woff2\",\"family\":\"Font {k}\",\"weight\":400,\"style\":\"normal\",\
            \"license\":\"OFL-1.1\",\"source\":\"https://example.com/font/{k}\",\"notice\":null}}", 0xf0 + k, 0xa0 + k).unwrap();
    }
    let mut s = String::from("{\"format\":\"lair-theme\",\"formatVersion\":1,\"id\":\"t-0123456789ab\",\"name\":\"  Smoke theme  \",\
        \"revision\":12,\"updatedAt\":\"2026-12-09T10:00:00.000Z\",");
    write!(s, "\"values\":{{{values}}},\"light\":{{{colors}}},\"dark\":{{{colors}}},\"fonts\":{{{fonts}}},\"backgrounds\":{{").unwrap();
    for (k, area) in ["window", "sidebar", "chat", "panel"].iter().enumerate() {
        if k > 0 { s.push(','); }
        write!(s, "\"{area}\":{{\"image\":\"{:016x}.jpg\",\"opacity\":0.3,\"fit\":\"contain\",\"position\":\"bottom right\",\"blur\":4,\"range\":[3,250]", 0xb0 + k).unwrap();
        if *area == "window" {
            s.push_str(",\"video\":{\"file\":\"videos/0123456789abcdef.mp4\",\"name\":\"Sample.mp4\",\"bytes\":1234}");
        }
        s.push('}');
    }
    s.push_str("},\"icons\":{\"file\":\"00000000000000aa.json\",\"count\":40,\"sources\":[{\"license\":\"MIT\",\"source\":\"https://example.com/a\"},\
        {\"license\":\"own\"},{\"license\":\"CC0-1.0\",\"notice\":\"00000000000000bb.txt\"}]},\
        \"scene\":{\"entry\":\"index.html\",\"layer\":\"front\",\"files\":[{\"path\":\"index.html\",\"file\":\"0123456789abcdef.html\",\"bytes\":550}]}}");
    s.into_bytes()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let medium = theme_doc(0);
    cell("theme_file M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..1_000usize { sum += ty::theme_size(black_box(&medium)); }
        sum
    });
    let large = theme_doc(2000);
    cell("theme_file L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..100usize { sum += ty::theme_size(black_box(&large)); }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
