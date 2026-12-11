#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Img, Pos};
use sol::{Area, BgField, FileMapItem, Fit, FontItem, FontKey, FontKind, Kind, RawIconName, Reject, Row, WindowVideo};

// Host values and the pinned token table. Each lane turns them into its own
// records once, outside the timed runs. Strings travel hex-encoded ("-" is empty, "~" is absent).
struct Tokens<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Tokens<'a> {
    fn raw(&mut self) -> &'a str { self.0.next().expect("token") }
    fn number(&mut self) -> usize { self.raw().parse().unwrap() }
    fn bytes(&mut self) -> Vec<u8> {
        let t = self.raw();
        if t == "-" { return Vec::new(); }
        (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()
    }
    fn text(&mut self) -> String { String::from_utf8(self.bytes()).unwrap() }
    fn opt_text(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.raw(); None } else { Some(self.text()) }
    }
    fn f64(&mut self) -> f64 { f64::from_bits(u64::from_str_radix(self.raw(), 16).unwrap()) }
    fn opt_f64(&mut self) -> Option<f64> {
        if self.0.clone().next() == Some("~") { self.raw(); None } else { Some(self.f64()) }
    }
    fn strings(&mut self) -> Vec<String> { let n = self.number(); (0..n).map(|_| self.text()).collect() }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn opt_hex(text: Option<&str>) -> String { text.map_or("~".to_string(), hex) }
fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn pos_name(p: Pos) -> &'static str {
    match p { Pos::Center => "center", Pos::Top => "top", Pos::Bottom => "bottom", Pos::Left => "left", Pos::Right => "right" }
}
fn img_name(k: Img) -> &'static str { match k { Img::Png => "png", Img::Jpeg => "jpeg", Img::Webp => "webp" } }

mod host {
    use super::*;
    // A JS value: 0 undefined, 1 string, 2 number, 3 array (font items), 4 other, 5 object.
    pub struct HVal { pub tag: usize, pub text: String, pub num: f64, pub items: Vec<FontItem>, pub file_items: Vec<FileMapItem> }
    pub struct HBg {
        pub image: Option<String>, pub opacity: f64, pub fit: Fit, pub position: Pos, pub blur: f64,
        pub source: Option<String>, pub video: Option<WindowVideo>,
    }
    pub struct Cases {
        pub catalog: ty::Catalog,
        pub icons: Vec<String>,
    }
    impl Cases {
        pub fn read(line: &str, drop_file_label: bool) -> Self {
            let mut t = Tokens(line.split_whitespace());
            let n = t.number();
            let catalog = (0..n).map(|_| (t.text(), row(&mut t)))
                .filter(|(key, _)| !drop_file_label || key != "icons.fileLabel").map(ty::catalog_row).collect();
            let icons = t.strings();
            assert!(t.0.next().is_none());
            Self { catalog, icons }
        }
    }
    pub fn reject_name(r: Reject) -> &'static str {
        match r {
            Reject::UnknownKey => "unknown-key", Reject::BadFormat => "bad-format", Reject::OutOfRange => "out-of-range",
            Reject::ContrastLow => "contrast-low", Reject::FontMissing => "font-missing", Reject::UnknownIcon => "unknown-icon",
        }
    }
    pub fn field_name(f: BgField) -> &'static str {
        match f { BgField::Opacity => "opacity", BgField::Fit => "fit", BgField::Position => "position", BgField::Blur => "blur" }
    }
    pub fn fit_name(f: Fit) -> &'static str {
        match f { Fit::Cover => "cover", Fit::Contain => "contain", Fit::Tile => "tile", Fit::Center => "center" }
    }
    pub fn area_of(n: usize) -> Area { [Area::Window, Area::Sidebar, Area::Chat, Area::Panel, Area::Target][n] }
    pub fn fit_of(n: usize) -> Fit { [Fit::Cover, Fit::Contain, Fit::Tile, Fit::Center][n] }
    pub fn pos_of(n: usize) -> Pos { [Pos::Center, Pos::Top, Pos::Bottom, Pos::Left, Pos::Right][n] }
    pub fn kind_of(n: usize) -> Kind { [Kind::Color, Kind::Length, Kind::Number, Kind::Choice, Kind::Font, Kind::FileMap][n] }
    pub fn val(t: &mut Tokens) -> HVal {
        let tag = t.number();
        let text = t.text();
        let num = t.f64();
        let n = t.number();
        let items = (0..n).map(|_| {
            let key = [FontKey::Local, FontKey::File, FontKey::Other][t.number()];
            let name = t.text();
            FontItem { key, name, letters: t.number() == 1 }
        }).collect();
        let n = t.number();
        let file_items = (0..n).map(|_| {
            let key = t.text();
            let tag = t.number();
            let text = t.opt_text();
            let name = match tag {
                0 => RawIconName::Text(text.unwrap()), 1 => RawIconName::Null, 2 => RawIconName::Bool,
                3 => RawIconName::Number, 4 => RawIconName::Array, 5 => RawIconName::Object, _ => unreachable!(),
            };
            FileMapItem { key, name }
        }).collect();
        HVal { tag, text, num, items, file_items }
    }
    pub fn row(t: &mut Tokens) -> Row {
        let kind = kind_of(t.number());
        let min = t.opt_f64();
        let max = t.opt_f64();
        let step = t.opt_f64();
        let min_alpha = t.opt_f64();
        Row { kind, min, max, step, min_alpha, options: t.strings() }
    }
    pub fn bg(t: &mut Tokens) -> HBg {
        let image = t.opt_text();
        let opacity = t.f64();
        let fit = fit_of(t.number());
        let position = pos_of(t.number());
        let blur = t.f64();
        let source = t.opt_text();
        let video = t.opt_text().map(|file| WindowVideo { file, name: t.text(), bytes: t.raw().parse().unwrap() });
        HBg { image, opacity, fit, position, blur, source, video }
    }
    pub fn fonts(kinds: impl Iterator<Item = (FontKind, String)>) -> String {
        let parts: Vec<String> = kinds.map(|(k, n)| format!("{}:{}", if k == FontKind::Local { "L" } else { "F" }, hex(&n))).collect();
        format!("F{}", parts.join(","))
    }
    pub fn show_bg(bg: Result<&sol::Bg, (BgField, Reject)>) -> String {
        match bg {
            Ok(b) => {
                let video = b.video.as_ref().map_or("~".to_string(), |v| format!("{},{},{}", hex(&v.file), hex(&v.name), v.bytes));
                format!("ok {} {} {} {} {} {} {}", bits(b.opacity), fit_name(b.fit), pos_name(b.position),
                    bits(b.blur), opt_hex(b.image.as_deref()), opt_hex(b.source.as_deref()), video)
            }
            Err((field, code)) => format!("bad {} {}", field_name(field), reject_name(code)),
        }
    }
    pub fn show_file_map<'a>(bad: bool, unknown: bool, pairs: impl Iterator<Item = (&'a str, &'a str)>) -> String {
        let mut pairs: Vec<_> = pairs.collect();
        pairs.sort_unstable_by_key(|(key, _)| *key);
        let pairs = pairs.iter().map(|(key, name)| format!("{key}={name}")).collect::<Vec<_>>().join(",");
        format!("{} {} {}", u8::from(bad), u8::from(unknown), if pairs.is_empty() { "-" } else { &pairs })
    }
}
use host::*;

// ---- hand Rust records
#[cfg(lane_hand)]
mod ty {
    use super::*;
    use super::sol::{check_background_fields, check_theme_value, Bg, BgPatch, PatchEntry, Val, Value};
    pub type Catalog = std::collections::HashMap<String, Row>;
    pub fn catalog_row(pair: (String, Row)) -> (String, Row) { pair }
    pub fn hand_val(h: &HVal) -> Val<'_> {
        match h.tag {
            0 => Val::Absent, 1 => Val::Text(&h.text), 2 => Val::Num(h.num), 3 => Val::List(&h.items),
            5 => Val::Object(&h.file_items), _ => Val::Other,
        }
    }
    pub fn show(r: &Result<Value, Reject>) -> String {
        match r {
            Err(code) => format!("E{}", reject_name(*code)),
            Ok(Value::Text(s)) => format!("T{}", hex(s)),
            Ok(Value::Num(x)) => format!("N{}", bits(*x)),
            Ok(Value::Fonts(list)) => fonts(list.iter().map(|e| (e.kind, e.name.clone()))),
        }
    }
    pub fn value(row: &Row, v: HVal, ids: &Vec<String>, icons: &Vec<String>) -> String { show(&check_theme_value(row, &hand_val(&v), ids, icons)) }
    pub fn value_len(row: &Row, v: &HVal, ids: &Vec<String>) -> usize {
        match check_theme_value(row, &hand_val(v), ids, &[]) {
            Err(code) => code as usize, Ok(Value::Text(s)) => s.len(), Ok(Value::Num(x)) => x.to_bits() as usize & 255,
            Ok(Value::Fonts(list)) => list.len(),
        }
    }
    pub fn background(fields: [HVal; 4], area: Area, base: &HBg) -> String {
        let r = bg_raw(&fields, area, base);
        show_bg(r.as_ref().map_err(|e| (e.field, e.code)))
    }
    pub fn bg_raw(fields: &[HVal; 4], area: Area, base: &HBg) -> Result<Bg, sol::BgBad> {
        let base = Bg {
            image: base.image.clone(), opacity: base.opacity, fit: base.fit, position: base.position,
            blur: base.blur, source: base.source.clone(), video: base.video.clone(),
        };
        let patch = BgPatch { opacity: hand_val(&fields[0]), fit: hand_val(&fields[1]), position: hand_val(&fields[2]), blur: hand_val(&fields[3]) };
        check_background_fields(&patch, area, &base)
    }
    pub fn bg_code(fields: &[HVal; 4], area: Area, base: &HBg) -> usize {
        match bg_raw(fields, area, base) { Ok(b) => (b.opacity * 100.0) as usize + b.fit as usize + b.blur as usize, Err(e) => e.field as usize * 7 + e.code as usize }
    }
    pub fn patch(entries: Vec<(String, HVal)>, ids: &Vec<String>, tables: &Cases) -> String {
        let list: Vec<PatchEntry> = entries.iter().map(|(k, v)| PatchEntry { key: k, value: hand_val(v) }).collect();
        let result = sol::check_theme_patch(&list, &tables.catalog, ids, &tables.icons);
        let applied: Vec<String> = result.applied.iter().map(|(k, v)| format!("{}={}", hex(k), show(&Ok(v.clone())))).collect();
        let rejected: Vec<String> = result.rejected.iter().map(|(k, c)| format!("{}={}", hex(k), reject_name(*c))).collect();
        format!("A{}|R{}", applied.join(";"), rejected.join(";"))
    }
    pub fn file_map(text: &str, icons: &Vec<String>) -> String {
        let parsed = sol::parse_file_icon_map(text, icons);
        show_file_map(parsed.bad, parsed.unknown, parsed.map.iter().map(|(key, name)| (key.as_str(), name.as_str())))
    }
    pub fn contrast(fg: &str, bg: &str) -> Option<String> {
        Some(sol::contrast_ratio(fg, bg).map_or("~".to_string(), bits))
    }
    pub fn header(bytes: &[u8]) -> Option<(Img, u64, u64)> {
        sol::image_header(bytes).map(|h| (h.kind, u64::from(h.width), u64::from(h.height)))
    }
}

// ---- Pruv records
#[cfg(not(lane_hand))]
mod ty {
    use super::*;
    use super::sol::{Bg, BgChecked, BgPatch, CatalogRow, Check, HeaderResult, PatchEntry, Val, Value};

    pub type Catalog = Vec<CatalogRow>;
    pub fn catalog_row((key, row): (String, Row)) -> CatalogRow { CatalogRow { key, row } }

    fn port_val(v: HVal) -> Val {
        match v.tag {
            0 => Val::Absent, 1 => Val::Text(v.text), 2 => Val::Num(v.num), 3 => Val::List(v.items),
            5 => Val::Object(v.file_items), _ => Val::Other,
        }
    }

    fn show(v: &Value) -> String {
        match v {
            Value::Text(s) => format!("T{}", hex(s)),
            Value::Num(x) => format!("N{}", bits(*x)),
            Value::Fonts(list) => fonts(list.iter().map(|e| (e.kind, e.name.clone()))),
        }
    }

    pub fn value(row: &Row, v: HVal, ids: &Vec<String>, icons: &Vec<String>) -> String {
        match sol::check_theme_value(row, &port_val(v), ids, icons) {
            Check::Accepted(value) => show(&value),
            Check::Rejected(code) => format!("E{}", reject_name(code)),
        }
    }

    pub fn value_len(row: &Row, v: &Val, ids: &Vec<String>) -> usize {
        match sol::check_theme_value(row, v, ids, &Vec::new()) {
            Check::Rejected(code) => code as usize,
            Check::Accepted(Value::Text(s)) => s.len(),
            Check::Accepted(Value::Num(x)) => x.to_bits() as usize & 255,
            Check::Accepted(Value::Fonts(list)) => list.len(),
        }
    }

    pub fn prepare_value(v: HVal) -> Val { port_val(v) }

    pub fn prepare_bg([opacity, fit, position, blur]: [HVal; 4]) -> BgPatch {
        BgPatch { opacity: port_val(opacity), fit: port_val(fit), position: port_val(position), blur: port_val(blur) }
    }

    pub fn background(fields: [HVal; 4], area: Area, base: &HBg) -> String {
        match bg_raw(&prepare_bg(fields), area, base) {
            BgChecked::Accepted(b) => show_bg(Ok(&b)),
            BgChecked::Rejected(e) => show_bg(Err((e.field, e.code))),
        }
    }

    fn bg_raw(fields: &BgPatch, area: Area, base: &HBg) -> BgChecked {
        let core = Bg {
            image: base.image.clone(), opacity: base.opacity, fit: base.fit, position: base.position,
            blur: base.blur, source: base.source.clone(), video: base.video.clone(),
        };
        sol::check_background_fields(fields, area, &core)
    }

    pub fn bg_code(fields: &BgPatch, area: Area, base: &HBg) -> usize {
        match bg_raw(fields, area, base) {
            BgChecked::Accepted(b) => (b.opacity * 100.0) as usize + b.fit as usize + b.blur as usize,
            BgChecked::Rejected(e) => e.field as usize * 7 + e.code as usize,
        }
    }

    pub fn patch(entries: Vec<(String, HVal)>, ids: &Vec<String>, tables: &Cases) -> String {
        let patch = entries.into_iter().map(|(key, raw)| PatchEntry { key, value: port_val(raw) }).collect();
        let result = sol::check_theme_patch(&tables.catalog, &patch, ids, &tables.icons);
        let applied: Vec<_> = result.applied.iter().map(|e| format!("{}={}", hex(&e.key), show(&e.value))).collect();
        let rejected: Vec<_> = result.rejected.iter().map(|e| format!("{}={}", hex(&e.key), reject_name(e.code))).collect();
        format!("A{}|R{}", applied.join(";"), rejected.join(";"))
    }

    pub fn file_map(text: &str, icons: &Vec<String>) -> String {
        let parsed = sol::parse_file_icon_map(text, icons);
        show_file_map(parsed.bad, parsed.unknown, parsed.pairs.iter().map(|pair| (pair.ext.as_str(), pair.name.as_str())))
    }

    pub fn contrast(_: &str, _: &str) -> Option<String> { None }

    pub fn header(bytes: &[u8]) -> Option<(Img, u64, u64)> {
        match sol::image_header(bytes) {
            HeaderResult::Found(h) => Some((h.kind, u64::from(h.width), u64::from(h.height))),
            HeaderResult::Missing => None,
        }
    }
}

fn case(line: &str, tables: &Cases) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.raw();
    let out = match op {
        "I" => {
            let kind = t.number();
            let v = t.text();
            let ok = match kind { 0 => sol::is_theme_id(&v), 1 => sol::is_image_name(&v), 2 => sol::is_font_name(&v), _ => sol::is_font_id(&v) };
            (ok as u8).to_string()
        }
        "N" => opt_hex(sol::clean_theme_name(&t.text()).as_deref()),
        "M" => {
            let base = t.text();
            let names = t.strings();
            let name = sol::theme_import_name(&base, &names);
            hex(&name)
        }
        "G" => opt_hex(sol::rgb_function_to_hex(&t.text()).as_deref()),
        "C" => opt_hex(sol::normalize_color(&t.text()).as_deref()),
        "P" => sol::coerce_position_text(&t.text()).map_or("~", pos_name).to_string(),
        "H" => match ty::header(&t.bytes()) { Some((k, w, h)) => format!("{} {w} {h}", img_name(k)), None => "~".to_string() },
        "R" => {
            let fg = t.text();
            let bg = t.text();
            ty::contrast(&fg, &bg).unwrap_or_else(|| "skip".to_string())
        }
        "X" => {
            let px = t.number() == 1;
            sol::coerce_number_text(&t.text(), px).map_or("~".to_string(), bits)
        }
        "O" => {
            let area = area_of(t.number());
            let v = t.f64();
            format!("{} {}", bits(sol::bg_opacity_max(area)), bits(sol::round_bg_opacity(v)))
        }
        "V" => {
            let row = row(&mut t);
            let v = val(&mut t);
            let ids = t.strings();
            ty::value(&row, v, &ids, &tables.icons)
        }
        "F" => ty::file_map(&t.text(), &tables.icons),
        "T" => {
            let n = t.number();
            let entries = (0..n).map(|_| (t.text(), val(&mut t))).collect();
            let ids = t.strings();
            ty::patch(entries, &ids, tables)
        }
        "B" => {
            let area = area_of(t.number());
            let base = bg(&mut t);
            let fields = [val(&mut t), val(&mut t), val(&mut t), val(&mut t)];
            ty::background(fields, area, &base)
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t.0.next().is_none());
    out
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

fn olen(s: &Option<String>) -> usize { s.as_ref().map_or(1, |s| s.len()) }

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // rgb_position M: 1e6 short strings through rgb_function_to_hex, normalize_color and coerce_position_text.
    let colors: Vec<String> = ["rgb(12, 34, 56)", "rgba(255 128 0 / 50%)", "#a1b2c3", "#abc", "RGBA(1,2,3,.25)", "rgb(300,0,0)", "red", " rgb(0 0 0) "]
        .iter().map(|s| s.to_string()).collect();
    let positions: Vec<String> = ["bottom right", "center top", "left", "Top  Left", "center center", "middle top", "right"].iter().map(|s| s.to_string()).collect();
    cell("rgb_position M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += match i % 3 {
                0 => olen(&black_box(sol::rgb_function_to_hex(black_box(&colors[i % 8])))),
                1 => olen(&black_box(sol::normalize_color(black_box(&colors[(i / 3) % 8])))),
                _ => sol::coerce_position_text(black_box(&positions[i % 7])).map_or(9, |p| p as usize),
            };
        }
        sum
    });
    // image_header M: PNG, JPEG with 20 segments before SOF0, GIF (no answer), three WebP forms; 1e6 calls.
    let mut png = vec![0x89u8, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 7, 128, 0, 0, 4, 56];
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut jpeg = vec![0xffu8, 0xd8];
    for k in 0..20u8 { jpeg.extend_from_slice(&[0xff, 0xe0 + (k % 15), 0, 18]); jpeg.extend(std::iter::repeat(k).take(16)); }
    jpeg.extend_from_slice(&[0xff, 0xc0, 0, 17, 8, 4, 56, 7, 128, 3, 1, 34, 0, 2, 17, 1, 3, 17, 1]);
    let gif = b"GIF89a\x80\x07\x38\x04\xf7\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    let mut vp8x = b"RIFF\x00\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x10\x00\x00\x00".to_vec();
    vp8x.extend_from_slice(&[0x7f, 0x07, 0x00, 0x37, 0x04, 0x00, 0, 0]);
    let mut vp8 = b"RIFF\x00\x00\x00\x00WEBPVP8 \x0a\x00\x00\x00\x10\x00\x00\x00\x9d\x01\x2a".to_vec();
    vp8.extend_from_slice(&[0x80, 0x07, 0x38, 0x04, 0, 0, 0, 0]);
    let mut vp8l = b"RIFF\x00\x00\x00\x00WEBPVP8L\x0a\x00\x00\x00\x2f".to_vec();
    vp8l.extend_from_slice(&[0x7f, 0xc7, 0x0d, 0x01, 0, 0, 0, 0, 0]);
    let images = [png, jpeg, gif, vp8x, vp8, vp8l];
    cell("image_header M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += ty::header(black_box(&images[i % 6])).map_or(1, |(k, w, h)| k as usize + (w + h) as usize);
        }
        sum
    });
    // import_name L: 500 taken names ("Theme", "Theme (2)" .. "Theme (12)" and 488 others), 1e4 calls on four bases.
    let mut names: Vec<String> = vec!["Theme".to_string()];
    names.extend((2..=12).map(|k| format!("theme ({k})")));
    names.extend((0..488).map(|k| format!("Imported palette number {k} 테마")));
    let bases: Vec<String> = ["Theme", "Fresh look", "Imported palette number 7 테마", "A very long imported theme name that is over"].iter().map(|s| s.to_string()).collect();
    cell("import_name L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += black_box(sol::theme_import_name(black_box(&bases[i % 4]), black_box(&names))).len(); }
        sum
    });
    f64_cells(rounds);
}

fn f64_cells(rounds: usize) {
    // coerce_number M: 1e6 short strings with and without "px".
    let texts: Vec<String> = ["8px", " 12 ", "0.5", "-3.25", "16PX ", "abc", "1e3", "  0.125  "].iter().map(|s| s.to_string()).collect();
    cell("coerce_number M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            sum += sol::coerce_number_text(black_box(&texts[i % 8]), i % 2 == 0).map_or(1, |x| x.to_bits() as usize & 1023);
        }
        sum
    });
    // check_value M: every token kind (colors with and without minAlpha, lengths, numbers, the icon set, fonts); 1e5 calls.
    let row = |kind: usize, min: Option<f64>, max: Option<f64>, step: Option<f64>, min_alpha: Option<f64>, options: &[&str]| Row {
        kind: kind_of(kind), min, max, step, min_alpha, options: options.iter().map(|s| s.to_string()).collect(),
    };
    let text = |s: &str| HVal { tag: 1, text: s.to_string(), num: 0.0, items: Vec::new(), file_items: Vec::new() };
    let num = |x: f64| HVal { tag: 2, text: String::new(), num: x, items: Vec::new(), file_items: Vec::new() };
    let item = |k: FontKey, n: &str| FontItem { key: k, name: n.to_string(), letters: true };
    let sets = ["regular", "thin", "light", "bold", "fill", "duotone"];
    let ids: Vec<String> = (0..6).map(|k| format!("{:016x}", 0xabcdef0123456789u64.wrapping_mul(k + 1))).collect();
    let pairs: Vec<(Row, HVal)> = vec![
        (row(0, None, None, None, None, &[]), text("#1e1e2ecc")),
        (row(0, None, None, None, Some(0.7), &[]), text("rgba(200, 200, 200, 0.5)")),
        (row(0, None, None, None, Some(0.4), &[]), text("rgb(10 20 30)")),
        (row(1, Some(0.0), Some(12.0), Some(1.0), None, &[]), text("8px")),
        (row(1, Some(0.0), Some(20.0), Some(1.0), None, &[]), num(16.0)),
        (row(2, Some(0.85), Some(1.25), Some(0.05), None, &[]), num(1.07)),
        (row(2, Some(0.75), Some(1.75), Some(0.05), None, &[]), text(" 1.5 ")),
        (row(3, None, None, None, None, &sets), text("duotone")),
        (row(4, None, None, None, None, &[]), HVal { tag: 3, text: String::new(), num: 0.0,
            items: vec![item(FontKey::Local, "  Noto Sans KR  "), item(FontKey::File, &ids[3]), item(FontKey::Local, "Fira Code")], file_items: Vec::new() }),
    ];
    #[cfg(not(lane_hand))]
    let pairs: Vec<_> = pairs.into_iter().map(|(row, value)| (row, ty::prepare_value(value))).collect();
    cell("check_value M", rounds, || {
        let mut sum = 0usize;
        for i in 0..100_000usize {
            let (r, v) = &pairs[i % pairs.len()];
            sum += ty::value_len(black_box(r), black_box(v), &ids);
        }
        sum
    });
    // background M: four field sets per area, 2e5 calls.
    let base = HBg { image: Some("0123456789abcdef.jpg".to_string()), opacity: 0.12, fit: Fit::Cover, position: Pos::Center, blur: 0.0, source: Some("x.jpg".to_string()), video: None };
    let absent = || HVal { tag: 0, text: String::new(), num: 0.0, items: Vec::new(), file_items: Vec::new() };
    let field_sets: Vec<[HVal; 4]> = vec![
        [text("0.35"), text("contain"), text("bottom right"), text("8px")],
        [num(0.5), absent(), text("top"), num(4.0)],
        [num(0.9), text("tile"), absent(), absent()],
        [absent(), text("cover"), text("center top"), text("30px")],
    ];
    #[cfg(lane_hand)]
    let prepared = &field_sets;
    #[cfg(not(lane_hand))]
    let prepared: Vec<_> = field_sets.into_iter().map(ty::prepare_bg).collect();
    cell("background M", rounds, || {
        let mut sum = 0usize;
        for i in 0..200_000usize {
            sum += ty::bg_code(black_box(&prepared[i % 4]), area_of(i % 5), &base);
        }
        sum
    });
}

fn main() {
    let mode = std::env::args().nth(1);
    match mode.as_deref() {
        Some("cases" | "cases-drop-file-label") => {
            let mut lines = io::stdin().lock().lines();
            let tables = Cases::read(&lines.next().expect("catalog header").unwrap(), mode.as_deref() == Some("cases-drop-file-label"));
            for line in lines { println!("{}", case(&line.unwrap(), &tables)); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
