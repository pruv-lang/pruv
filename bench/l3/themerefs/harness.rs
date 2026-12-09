#![allow(dead_code, unused_imports)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run, and the results
// back into neutral data for printing.
#[derive(Clone)]
pub enum ValD { Text(String), Num(f64), Fonts(Vec<(bool, String)>) }
#[derive(Clone)]
pub enum NoticeD { Absent, Null, Id(String) }
#[derive(Clone)]
pub struct FontD { pub file: String, pub family: String, pub weight: f64, pub style: String, pub license: String, pub source: String, pub notice: NoticeD }
#[derive(Clone)]
pub struct BgD { pub area: usize, pub image: Option<String>, pub opacity: f64, pub fit: usize, pub pos: usize, pub blur: f64, pub range: Option<(u8, u8)> }
#[derive(Clone)]
pub struct SrcD { pub license: usize, pub source: Option<String>, pub notice: Option<String> }
#[derive(Clone)]
pub struct IconsD { pub file: String, pub count: i64, pub sources: Vec<SrcD> }
#[derive(Clone)]
pub struct ThemeD {
    pub name: String, pub values: Vec<(String, ValD)>, pub light: Vec<(String, ValD)>, pub dark: Vec<(String, ValD)>,
    pub bgs: Vec<BgD>, pub fonts: Vec<(String, FontD)>, pub icons: Option<IconsD>,
}
#[derive(Clone)]
pub struct ImageD { pub name: String, pub file: String, pub range: Option<(u8, u8)> }
#[derive(Clone)]
pub struct RefD { pub file: String, pub id: String, pub font: FontD }
pub struct LicD { pub font: bool, pub name: String, pub count: Option<i64>, pub license: String, pub source: String, pub notice: Option<String> }

// hand: values as `Vec<(String, Value)>` with the `Value` enum; rs/rust: the same lists as `Vec<Pair>` (kind + payload
// fields, LMAPPLAN108-G1 / LMAPVU-G2); rs/llvm: the same flat records as pruv_elements in PruvOwned.
#[cfg(lane_hand)]
mod ty {
    use super::*;
    use sol::{Area, AreaBg, Fit, FontDef, FontEntry, FontFile, FontKind, FontRef, IconLicense, IconSource, Icons, ImageRef, LicKind,
        License, Notice, NoticeRef, Pos, Range, Theme, Value};
    pub type T = Theme;
    pub type Images = Vec<ImageRef>;
    pub type Refs = Vec<FontRef>;
    pub type Notices = Vec<NoticeRef>;
    pub type Src = IconSource;
    pub type Defs = Vec<FontDef>;
    pub type IconsOpt = Option<Icons>;
    pub type Lics = Vec<License>;
    const AREA: [Area; 5] = [Area::Window, Area::Sidebar, Area::Chat, Area::Panel, Area::Target];
    const FIT: [Fit; 4] = [Fit::Cover, Fit::Contain, Fit::Tile, Fit::Center];
    const POS: [Pos; 5] = [Pos::Center, Pos::Top, Pos::Bottom, Pos::Left, Pos::Right];
    const LIC: [IconLicense; 7] = [IconLicense::Mit, IconLicense::Isc, IconLicense::Apache2, IconLicense::Ofl11, IconLicense::Cc0, IconLicense::User, IconLicense::Own];
    fn range(r: Option<(u8, u8)>) -> Option<Range> { r.map(|(lo, hi)| Range { lo, hi }) }
    fn font(f: &FontD) -> FontFile {
        let notice = match &f.notice { NoticeD::Absent => Notice::Absent, NoticeD::Null => Notice::Null, NoticeD::Id(s) => Notice::Id(s.clone()) };
        FontFile { file: f.file.clone(), family: f.family.clone(), weight: f.weight, style: f.style.clone(), license: f.license.clone(), source: f.source.clone(), notice }
    }
    fn font_back(f: &FontFile) -> FontD {
        let notice = match &f.notice { Notice::Absent => NoticeD::Absent, Notice::Null => NoticeD::Null, Notice::Id(s) => NoticeD::Id(s.clone()) };
        FontD { file: f.file.clone(), family: f.family.clone(), weight: f.weight, style: f.style.clone(), license: f.license.clone(), source: f.source.clone(), notice }
    }
    fn vmap(list: &[(String, ValD)]) -> Vec<(String, Value)> {
        list.iter().map(|(k, v)| (k.clone(), match v {
            ValD::Text(s) => Value::Text(s.clone()),
            ValD::Num(n) => Value::Num(*n),
            ValD::Fonts(l) => Value::Fonts(l.iter().map(|(file, name)| FontEntry { kind: if *file { FontKind::File } else { FontKind::Local }, name: name.clone() }).collect()),
        })).collect()
    }
    fn vmap_back(list: &[(String, Value)]) -> Vec<(String, ValD)> {
        list.iter().map(|(k, v)| (k.clone(), match v {
            Value::Text(s) => ValD::Text(s.clone()),
            Value::Num(n) => ValD::Num(*n),
            Value::Fonts(l) => ValD::Fonts(l.iter().map(|e| (e.kind == FontKind::File, e.name.clone())).collect()),
        })).collect()
    }
    fn src_of(s: &SrcD) -> IconSource { IconSource { license: LIC[s.license], source: s.source.clone(), notice: s.notice.clone() } }
    pub fn src(s: &SrcD) -> Src { src_of(s) }
    pub fn src_back(s: &Src) -> SrcD { SrcD { license: s.license as usize, source: s.source.clone(), notice: s.notice.clone() } }
    pub fn icons(i: &Option<IconsD>) -> IconsOpt { i.as_ref().map(|i| Icons { file: i.file.clone(), count: i.count, sources: i.sources.iter().map(src_of).collect() }) }
    fn icons_back(i: &Option<Icons>) -> Option<IconsD> { i.as_ref().map(|i| IconsD { file: i.file.clone(), count: i.count, sources: i.sources.iter().map(src_back).collect() }) }
    pub fn defs(list: &[(String, FontD)]) -> Defs { list.iter().map(|(id, f)| FontDef { id: id.clone(), font: font(f) }).collect() }
    pub fn theme(t: &ThemeD) -> T {
        Theme { name: t.name.clone(), values: vmap(&t.values), light: vmap(&t.light), dark: vmap(&t.dark),
            backgrounds: t.bgs.iter().map(|b| AreaBg { area: AREA[b.area], image: b.image.clone(), opacity: b.opacity, fit: FIT[b.fit], position: POS[b.pos], blur: b.blur, range: range(b.range) }).collect(),
            fonts: defs(&t.fonts), icons: icons(&t.icons) }
    }
    pub fn theme_back(t: &T) -> ThemeD {
        ThemeD { name: t.name.clone(), values: vmap_back(&t.values), light: vmap_back(&t.light), dark: vmap_back(&t.dark),
            bgs: t.backgrounds.iter().map(|b| BgD { area: b.area as usize, image: b.image.clone(), opacity: b.opacity, fit: b.fit as usize, pos: b.position as usize, blur: b.blur, range: b.range.map(|r| (r.lo, r.hi)) }).collect(),
            fonts: t.fonts.iter().map(|d| (d.id.clone(), font_back(&d.font))).collect(), icons: icons_back(&t.icons) }
    }
    pub fn images(list: &[ImageD]) -> Images { list.iter().map(|i| ImageRef { name: i.name.clone(), file: i.file.clone(), range: range(i.range) }).collect() }
    pub fn refs(list: &[RefD]) -> Refs { list.iter().map(|r| FontRef { file: r.file.clone(), id: r.id.clone(), font: font(&r.font) }).collect() }
    pub fn notices(list: &[(String, String)]) -> Notices { list.iter().map(|(n, f)| NoticeRef { name: n.clone(), file: f.clone() }).collect() }
    pub fn rewrite(t: T, images: &Images, refs: &Refs) -> T { sol::rewrite_refs(t, images, refs) }
    pub fn icon(s: Src, notices: &Notices) -> Src { sol::rewrite_icon_source(s, notices) }
    pub fn lic(d: &Defs, i: &IconsOpt) -> Lics { sol::rebuild_licenses(d, i) }
    pub fn lics_back(l: &Lics) -> Vec<LicD> {
        l.iter().map(|r| LicD { font: r.kind == LicKind::Font, name: r.name.clone(), count: r.count, license: r.license.clone(), source: r.source.clone(), notice: r.notice.clone() }).collect()
    }
    pub fn size(t: &T) -> usize { t.values.len() + t.light.len() + t.dark.len() + t.backgrounds.len() + t.fonts.len() }
    pub fn src_size(s: &Src) -> usize { s.notice.as_ref().map_or(0, |n| n.len()) }
    pub fn lics_size(l: &Lics) -> usize { l.len() + l.iter().map(|r| r.notice.as_ref().map_or(0, |n| n.len())).sum::<usize>() }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::*;
    use sol::{Area, AreaBg, Fit, FontDef, FontFile, FontKind, FontRec, FontRef, IconLicense, IconSource, Icons, ImageRef, LicKind,
        License, Notice, NoticeRef, Pair, Pos, Range, Theme, ValKind};
    pub type T = Theme;
    pub type Images = Vec<ImageRef>;
    pub type Refs = Vec<FontRef>;
    pub type Notices = Vec<NoticeRef>;
    pub type Src = IconSource;
    pub type Defs = Vec<FontDef>;
    pub type IconsOpt = Option<Icons>;
    pub type Lics = Vec<License>;
    const AREA: [Area; 5] = [Area::Window, Area::Sidebar, Area::Chat, Area::Panel, Area::Target];
    const FIT: [Fit; 4] = [Fit::Cover, Fit::Contain, Fit::Tile, Fit::Center];
    const POS: [Pos; 5] = [Pos::Center, Pos::Top, Pos::Bottom, Pos::Left, Pos::Right];
    const LIC: [IconLicense; 7] = [IconLicense::Mit, IconLicense::Isc, IconLicense::Apache2, IconLicense::Ofl11, IconLicense::Cc0, IconLicense::User, IconLicense::Own];
    fn range(r: Option<(u8, u8)>) -> Option<Range> { r.map(|(lo, hi)| Range { lo, hi }) }
    fn font(f: &FontD) -> FontFile {
        let notice = match &f.notice { NoticeD::Absent => Notice::Absent, NoticeD::Null => Notice::Null, NoticeD::Id(s) => Notice::Id(s.clone()) };
        FontFile { file: f.file.clone(), family: f.family.clone(), weight: f.weight, style: f.style.clone(), license: f.license.clone(), source: f.source.clone(), notice }
    }
    fn font_back(f: &FontFile) -> FontD {
        let notice = match &f.notice { Notice::Absent => NoticeD::Absent, Notice::Null => NoticeD::Null, Notice::Id(s) => NoticeD::Id(s.clone()) };
        FontD { file: f.file.clone(), family: f.family.clone(), weight: f.weight, style: f.style.clone(), license: f.license.clone(), source: f.source.clone(), notice }
    }
    fn vmap(list: &[(String, ValD)]) -> Vec<Pair> {
        list.iter().map(|(k, v)| match v {
            ValD::Text(s) => Pair { key: k.clone(), kind: ValKind::Text, text: s.clone(), num: 0.0, fonts: Vec::new() },
            ValD::Num(n) => Pair { key: k.clone(), kind: ValKind::Num, text: String::new(), num: *n, fonts: Vec::new() },
            ValD::Fonts(l) => Pair { key: k.clone(), kind: ValKind::Fonts, text: String::new(), num: 0.0,
                fonts: l.iter().map(|(file, name)| FontRec { kind: if *file { FontKind::File } else { FontKind::Local }, name: name.clone() }).collect() },
        }).collect()
    }
    fn vmap_back(list: &[Pair]) -> Vec<(String, ValD)> {
        list.iter().map(|p| (p.key.clone(), match p.kind {
            ValKind::Text => ValD::Text(p.text.clone()),
            ValKind::Num => ValD::Num(p.num),
            ValKind::Fonts => ValD::Fonts(p.fonts.iter().map(|e| (e.kind == FontKind::File, e.name.clone())).collect()),
        })).collect()
    }
    fn src_of(s: &SrcD) -> IconSource { IconSource { license: LIC[s.license], source: s.source.clone(), notice: s.notice.clone() } }
    pub fn src(s: &SrcD) -> Src { src_of(s) }
    pub fn src_back(s: &Src) -> SrcD { SrcD { license: s.license as usize, source: s.source.clone(), notice: s.notice.clone() } }
    pub fn icons(i: &Option<IconsD>) -> IconsOpt { i.as_ref().map(|i| Icons { file: i.file.clone(), count: i.count, sources: i.sources.iter().map(src_of).collect() }) }
    fn icons_back(i: &Option<Icons>) -> Option<IconsD> { i.as_ref().map(|i| IconsD { file: i.file.clone(), count: i.count, sources: i.sources.iter().map(src_back).collect() }) }
    pub fn defs(list: &[(String, FontD)]) -> Defs { list.iter().map(|(id, f)| FontDef { id: id.clone(), font: font(f) }).collect() }
    pub fn theme(t: &ThemeD) -> T {
        Theme { name: t.name.clone(), values: vmap(&t.values), light: vmap(&t.light), dark: vmap(&t.dark),
            backgrounds: t.bgs.iter().map(|b| AreaBg { area: AREA[b.area], image: b.image.clone(), opacity: b.opacity, fit: FIT[b.fit], position: POS[b.pos], blur: b.blur, range: range(b.range) }).collect(),
            fonts: defs(&t.fonts), icons: icons(&t.icons) }
    }
    pub fn theme_back(t: &T) -> ThemeD {
        ThemeD { name: t.name.clone(), values: vmap_back(&t.values), light: vmap_back(&t.light), dark: vmap_back(&t.dark),
            bgs: t.backgrounds.iter().map(|b| BgD { area: b.area as usize, image: b.image.clone(), opacity: b.opacity, fit: b.fit as usize, pos: b.position as usize, blur: b.blur, range: b.range.as_ref().map(|r| (r.lo, r.hi)) }).collect(),
            fonts: t.fonts.iter().map(|d| (d.id.clone(), font_back(&d.font))).collect(), icons: icons_back(&t.icons) }
    }
    pub fn images(list: &[ImageD]) -> Images { list.iter().map(|i| ImageRef { name: i.name.clone(), file: i.file.clone(), range: range(i.range) }).collect() }
    pub fn refs(list: &[RefD]) -> Refs { list.iter().map(|r| FontRef { file: r.file.clone(), id: r.id.clone(), font: font(&r.font) }).collect() }
    pub fn notices(list: &[(String, String)]) -> Notices { list.iter().map(|(n, f)| NoticeRef { name: n.clone(), file: f.clone() }).collect() }
    pub fn rewrite(t: T, images: &Images, refs: &Refs) -> T { sol::rewrite_refs(t, images, refs) }
    pub fn icon(s: Src, notices: &Notices) -> Src { sol::rewrite_icon_source(s, notices) }
    pub fn lic(d: &Defs, i: &IconsOpt) -> Lics { sol::rebuild_licenses(d, i) }
    pub fn lics_back(l: &Lics) -> Vec<LicD> {
        l.iter().map(|r| LicD { font: r.kind == LicKind::Font, name: r.name.clone(), count: r.count, license: r.license.clone(), source: r.source.clone(), notice: r.notice.clone() }).collect()
    }
    pub fn size(t: &T) -> usize { t.values.len() + t.light.len() + t.dark.len() + t.backgrounds.len() + t.fonts.len() }
    pub fn src_size(s: &Src) -> usize { s.notice.as_ref().map_or(0, |n| n.len()) }
    pub fn lics_size(l: &Lics) -> usize { l.len() + l.iter().map(|r| r.notice.as_ref().map_or(0, |n| n.len())).sum::<usize>() }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use sol::pruv_elements::{self as e, PruvOption, PruvRecordOption};
    use sol::pruv_owned::{PruvOwned, PruvText};
    pub type T = e::Theme;
    pub type Images = PruvOwned<e::ImageRef>;
    pub type Refs = PruvOwned<e::FontRef>;
    pub type Notices = PruvOwned<e::NoticeRef>;
    pub type Src = e::IconSource;
    pub type Defs = PruvOwned<e::FontDef>;
    pub type IconsOpt = PruvRecordOption<e::Icons>;
    pub type Lics = PruvOwned<e::License>;
    const AREA: [e::Area; 5] = [e::Area::Window, e::Area::Sidebar, e::Area::Chat, e::Area::Panel, e::Area::Target];
    const FIT: [e::Fit; 4] = [e::Fit::Cover, e::Fit::Contain, e::Fit::Tile, e::Fit::Center];
    const POS: [e::Pos; 5] = [e::Pos::Center, e::Pos::Top, e::Pos::Bottom, e::Pos::Left, e::Pos::Right];
    const LIC: [e::IconLicense; 7] = [e::IconLicense::Mit, e::IconLicense::Isc, e::IconLicense::Apache2, e::IconLicense::Ofl11, e::IconLicense::Cc0, e::IconLicense::User, e::IconLicense::Own];
    fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    fn opt(s: &Option<String>) -> PruvOption<PruvText> { match s { Some(v) => PruvOption::Some(text(v)), None => PruvOption::None } }
    fn opt_back(s: &PruvOption<PruvText>) -> Option<String> { match s { PruvOption::Some(v) => Some(v.as_str().to_string()), PruvOption::None => None } }
    fn range(r: Option<(u8, u8)>) -> PruvOption<e::Range> { match r { Some((lo, hi)) => PruvOption::Some(e::Range { lo, hi }), None => PruvOption::None } }
    fn list<A, B: sol::pruv_owned::PruvElement>(src: &[A], f: impl Fn(&A) -> B) -> PruvOwned<B> {
        let mut out = PruvOwned::with_capacity(src.len());
        for a in src { out.push(f(a)); }
        out
    }
    fn font(f: &FontD) -> e::FontFile {
        let notice = match &f.notice { NoticeD::Absent => e::Notice::Absent, NoticeD::Null => e::Notice::Null, NoticeD::Id(s) => e::Notice::Id(text(s)) };
        e::FontFile { file: text(&f.file), family: text(&f.family), weight: f.weight, style: text(&f.style), license: text(&f.license), source: text(&f.source), notice }
    }
    fn font_back(f: &e::FontFile) -> FontD {
        let notice = match &f.notice { e::Notice::Absent => NoticeD::Absent, e::Notice::Null => NoticeD::Null, e::Notice::Id(s) => NoticeD::Id(s.as_str().to_string()) };
        FontD { file: f.file.as_str().to_string(), family: f.family.as_str().to_string(), weight: f.weight, style: f.style.as_str().to_string(),
            license: f.license.as_str().to_string(), source: f.source.as_str().to_string(), notice }
    }
    fn vmap(src: &[(String, ValD)]) -> PruvOwned<e::Pair> {
        list(src, |(k, v)| match v {
            ValD::Text(s) => e::Pair { key: text(k), kind: e::ValKind::Text, text: text(s), num: 0.0, fonts: PruvOwned::with_capacity(0) },
            ValD::Num(n) => e::Pair { key: text(k), kind: e::ValKind::Num, text: text(""), num: *n, fonts: PruvOwned::with_capacity(0) },
            ValD::Fonts(l) => e::Pair { key: text(k), kind: e::ValKind::Fonts, text: text(""), num: 0.0,
                fonts: list(l, |(file, name)| e::FontRec { kind: if *file { e::FontKind::File } else { e::FontKind::Local }, name: text(name) }) },
        })
    }
    fn vmap_back(src: &PruvOwned<e::Pair>) -> Vec<(String, ValD)> {
        src.as_slice().iter().map(|p| (p.key.as_str().to_string(), match p.kind {
            e::ValKind::Text => ValD::Text(p.text.as_str().to_string()),
            e::ValKind::Num => ValD::Num(p.num),
            e::ValKind::Fonts => ValD::Fonts(p.fonts.as_slice().iter().map(|f| (f.kind == e::FontKind::File, f.name.as_str().to_string())).collect()),
        })).collect()
    }
    fn src_of(s: &SrcD) -> e::IconSource { e::IconSource { license: LIC[s.license], source: opt(&s.source), notice: opt(&s.notice) } }
    pub fn src(s: &SrcD) -> Src { src_of(s) }
    pub fn src_back(s: &Src) -> SrcD { SrcD { license: s.license as usize, source: opt_back(&s.source), notice: opt_back(&s.notice) } }
    fn icons_rec(i: &IconsD) -> e::Icons { e::Icons { file: text(&i.file), count: i.count, sources: list(&i.sources, src_of) } }
    pub fn icons(i: &Option<IconsD>) -> IconsOpt { match i { Some(i) => PruvRecordOption::Some(icons_rec(i)), None => PruvRecordOption::None } }
    fn icons_back(i: &PruvOption<e::Icons>) -> Option<IconsD> {
        match i {
            PruvOption::Some(i) => Some(IconsD { file: i.file.as_str().to_string(), count: i.count, sources: i.sources.as_slice().iter().map(src_back).collect() }),
            PruvOption::None => None,
        }
    }
    pub fn defs(src: &[(String, FontD)]) -> Defs { list(src, |(id, f)| e::FontDef { id: text(id), font: font(f) }) }
    pub fn theme(t: &ThemeD) -> T {
        e::Theme { name: text(&t.name), values: vmap(&t.values), light: vmap(&t.light), dark: vmap(&t.dark),
            backgrounds: list(&t.bgs, |b| e::AreaBg { area: AREA[b.area], image: opt(&b.image), opacity: b.opacity, fit: FIT[b.fit], position: POS[b.pos], blur: b.blur, range: range(b.range) }),
            fonts: defs(&t.fonts), icons: match &t.icons { Some(i) => PruvOption::Some(icons_rec(i)), None => PruvOption::None } }
    }
    pub fn theme_back(t: &T) -> ThemeD {
        ThemeD { name: t.name.as_str().to_string(), values: vmap_back(&t.values), light: vmap_back(&t.light), dark: vmap_back(&t.dark),
            bgs: t.backgrounds.as_slice().iter().map(|b| BgD { area: b.area as usize, image: opt_back(&b.image), opacity: b.opacity, fit: b.fit as usize, pos: b.position as usize, blur: b.blur,
                range: match &b.range { PruvOption::Some(r) => Some((r.lo, r.hi)), PruvOption::None => None } }).collect(),
            fonts: t.fonts.as_slice().iter().map(|d| (d.id.as_str().to_string(), font_back(&d.font))).collect(), icons: icons_back(&t.icons) }
    }
    pub fn images(src: &[ImageD]) -> Images { list(src, |i| e::ImageRef { name: text(&i.name), file: text(&i.file), range: range(i.range) }) }
    pub fn refs(src: &[RefD]) -> Refs { list(src, |r| e::FontRef { file: text(&r.file), id: text(&r.id), font: font(&r.font) }) }
    pub fn notices(src: &[(String, String)]) -> Notices { list(src, |(n, f)| e::NoticeRef { name: text(n), file: text(f) }) }
    pub fn rewrite(t: T, images: &Images, refs: &Refs) -> T { sol::rewrite_refs(t, images, refs) }
    pub fn icon(s: Src, notices: &Notices) -> Src { sol::rewrite_icon_source(s, notices) }
    pub fn lic(d: &Defs, i: &IconsOpt) -> Lics { sol::rebuild_licenses(d, i) }
    pub fn lics_back(l: &Lics) -> Vec<LicD> {
        l.as_slice().iter().map(|r| LicD { font: r.kind == e::LicKind::Font, name: r.name.as_str().to_string(),
            count: match r.count { PruvOption::Some(n) => Some(n), PruvOption::None => None }, license: r.license.as_str().to_string(),
            source: r.source.as_str().to_string(), notice: opt_back(&r.notice) }).collect()
    }
    pub fn size(t: &T) -> usize { t.values.len() + t.light.len() + t.dark.len() + t.backgrounds.len() + t.fonts.len() }
    pub fn src_size(s: &Src) -> usize { match &s.notice { PruvOption::Some(n) => n.len(), PruvOption::None => 0 } }
    pub fn lics_size(l: &Lics) -> usize {
        l.len() + l.as_slice().iter().map(|r| match &r.notice { PruvOption::Some(n) => n.len(), PruvOption::None => 0 }).sum::<usize>()
    }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn float(&mut self) -> f64 { f64::from_bits(self.token().parse().unwrap()) }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn none(&mut self) -> bool {
        if self.0.clone().next() == Some("~") { self.token(); true } else { false }
    }
    fn opt(&mut self) -> Option<String> { if self.none() { None } else { Some(self.text()) } }
    fn range(&mut self) -> Option<(u8, u8)> {
        if self.none() { return None; }
        assert_eq!(self.token(), "R");
        Some((self.token().parse().unwrap(), self.token().parse().unwrap()))
    }
    fn font(&mut self) -> FontD {
        let (file, family, weight, style, license, source) = (self.text(), self.text(), self.float(), self.text(), self.text(), self.text());
        let notice = match self.token() { "A" => NoticeD::Absent, "N" => NoticeD::Null, "I" => NoticeD::Id(self.text()), other => panic!("notice {other}") };
        FontD { file, family, weight, style, license, source, notice }
    }
    fn vmap(&mut self) -> Vec<(String, ValD)> {
        let n = self.number();
        (0..n).map(|_| {
            let key = self.text();
            let value = match self.token() {
                "T" => ValD::Text(self.text()),
                "N" => ValD::Num(self.float()),
                "F" => { let m = self.number(); ValD::Fonts((0..m).map(|_| (self.token() == "F", self.text())).collect()) }
                other => panic!("value {other}"),
            };
            (key, value)
        }).collect()
    }
    fn src(&mut self) -> SrcD { SrcD { license: self.number(), source: self.opt(), notice: self.opt() } }
    fn icons(&mut self) -> Option<IconsD> {
        if self.none() { return None; }
        assert_eq!(self.token(), "I");
        let file = self.text();
        let count = self.integer();
        let n = self.number();
        Some(IconsD { file, count, sources: (0..n).map(|_| self.src()).collect() })
    }
    fn defs(&mut self) -> Vec<(String, FontD)> { let n = self.number(); (0..n).map(|_| (self.text(), self.font())).collect() }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: &Option<String>) -> String { match text { Some(t) => hex(t), None => "~".to_string() } }
fn join(list: Vec<String>) -> String { if list.is_empty() { "-".to_string() } else { list.join(";") } }
fn show_font(f: &FontD) -> String {
    let notice = match &f.notice { NoticeD::Absent => "A".to_string(), NoticeD::Null => "N".to_string(), NoticeD::Id(s) => format!("I{}", hex(s)) };
    format!("{}:{}:{}:{}:{}:{}:{}", hex(&f.file), hex(&f.family), f.weight.to_bits(), hex(&f.style), hex(&f.license), hex(&f.source), notice)
}
fn show_map(map: &[(String, ValD)]) -> String {
    join(map.iter().map(|(k, v)| format!("{}={}", hex(k), match v {
        ValD::Text(s) => format!("T{}", hex(s)),
        ValD::Num(n) => format!("N{}", n.to_bits()),
        ValD::Fonts(l) => format!("F{}", l.iter().map(|(file, name)| format!("{}{}", if *file { 'F' } else { 'L' }, hex(name))).collect::<Vec<_>>().join(",")),
    })).collect())
}
fn show_src(s: &SrcD) -> String { format!("{}/{}/{}", s.license, opt_hex(&s.source), opt_hex(&s.notice)) }

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let answer = match op.as_str() {
        "R" => {
            let name = t_.text();
            let (values, light, dark) = (t_.vmap(), t_.vmap(), t_.vmap());
            let nb = t_.number();
            let bgs = (0..nb).map(|_| BgD { area: t_.number(), image: t_.opt(), opacity: t_.float(), fit: t_.number(), pos: t_.number(), blur: t_.float(), range: t_.range() }).collect();
            let fonts = t_.defs();
            let icons_ = t_.icons();
            let ni = t_.number();
            let imgs: Vec<ImageD> = (0..ni).map(|_| ImageD { name: t_.text(), file: t_.text(), range: t_.range() }).collect();
            let nr = t_.number();
            let rs: Vec<RefD> = (0..nr).map(|_| RefD { file: t_.text(), id: t_.text(), font: t_.font() }).collect();
            let theme_ = ThemeD { name, values, light, dark, bgs, fonts, icons: icons_ };
            let out = theme_back(&rewrite(theme(&theme_), &images(&imgs), &refs(&rs)));
            let bgs = join(out.bgs.iter().map(|b| format!("{}:{}:{}:{}:{}:{}:{}", b.area, opt_hex(&b.image), b.opacity.to_bits(), b.fit, b.pos, b.blur.to_bits(),
                match b.range { Some((lo, hi)) => format!("{lo}-{hi}"), None => "~".to_string() })).collect());
            let fonts = join(out.fonts.iter().map(|(id, f)| format!("{}:{}", hex(id), show_font(f))).collect());
            let icons_ = match &out.icons {
                Some(i) => format!("{}:{}:{}", hex(&i.file), i.count, i.sources.iter().map(show_src).collect::<Vec<_>>().join(",")),
                None => "~".to_string(),
            };
            format!("{}|{}|{}|{}|{}|{}|{}", hex(&out.name), show_map(&out.values), show_map(&out.light), show_map(&out.dark), bgs, fonts, icons_)
        }
        "I" => {
            let s = t_.src();
            let n = t_.number();
            let list: Vec<(String, String)> = (0..n).map(|_| (t_.text(), t_.text())).collect();
            show_src(&src_back(&icon(src(&s), &notices(&list))))
        }
        "C" => {
            let d = t_.defs();
            let i = t_.icons();
            let rows = lics_back(&lic(&defs(&d), &icons(&i)));
            join(rows.iter().map(|r| format!("{}:{}:{}:{}:{}:{}", if r.font { 0 } else { 1 }, hex(&r.name),
                match r.count { Some(n) => n.to_string(), None => "~".to_string() }, hex(&r.license), hex(&r.source), opt_hex(&r.notice))).collect())
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
    answer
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

/// One timed piece of a round: allocator counters and the clock are read around `calls` only.
struct Span { ns: u128, allocs: usize, heap: usize }
fn span<R>(calls: impl FnOnce() -> R) -> (R, Span) {
    let base = LIVE.load(Relaxed);
    let allocations = ALLOCS.load(Relaxed);
    PEAK.store(base, Relaxed);
    let start = Instant::now();
    let out = calls();
    let ns = start.elapsed().as_nanos();
    (out, Span { ns, allocs: ALLOCS.load(Relaxed) - allocations, heap: PEAK.load(Relaxed) - base })
}

/// `run` returns (check, ns, allocs, peak heap) of its timed spans; the round as a whole must free what it took.
fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> (usize, Span)) {
    let (expected, _) = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let (check, s) = run();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((s.ns, s.allocs, s.heap));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

/// Calls that take their input by value: inputs for a batch are built outside the spans, results dropped outside too.
fn batched<I, O>(calls: usize, batch: usize, mut make: impl FnMut(usize) -> I, mut call: impl FnMut(I) -> O, size: impl Fn(&O) -> usize) -> (usize, Span) {
    let mut total = Span { ns: 0, allocs: 0, heap: 0 };
    let mut sum = 0usize;
    let mut done = 0;
    let mut outs: Vec<O> = Vec::with_capacity(batch);
    while done < calls {
        let n = batch.min(calls - done);
        let inputs: Vec<I> = (0..n).map(|k| make(done + k)).collect();
        let ((), s) = span(|| { for input in inputs { outs.push(black_box(call(black_box(input)))); } });
        total.ns += s.ns;
        total.allocs += s.allocs;
        total.heap = total.heap.max(s.heap);
        for o in outs.drain(..) { sum = sum.wrapping_add(size(&o)); }
        done += n;
    }
    (sum, total)
}

// Smoke data: a realistic theme. Values hold colors / lengths (text and numbers) and a few font lists; one font family
// in four files (regular / bold / italic / bold italic), two families sharing an id on purpose.
fn smoke_font(i: usize) -> FontD {
    FontD { file: format!("{:016x}.woff2", 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(i as u64 + 1)), family: ["Inter", "Pretendard", "JetBrains Mono", "Noto Serif KR"][i % 4].to_string(),
        weight: [400.0, 700.0, 400.0, 700.0][i % 4], style: ["normal", "normal", "italic", "italic"][i % 4].to_string(), license: "OFL-1.1".to_string(),
        source: format!("https://fonts.example.test/{i}"), notice: if i % 2 == 0 { NoticeD::Id(format!("{:016x}", i * 7919)) } else { NoticeD::Null } }
}
fn smoke_values(n: usize, files: usize, salt: usize) -> Vec<(String, ValD)> {
    (0..n).map(|i| {
        let key = format!("{}-{}", ["accent", "surface", "text", "line", "radius", "gap", "shadow", "font"][i % 8], i);
        let v = match i % 8 {
            4 | 5 => ValD::Num((i * 3 + salt) as f64 * 0.5),
            7 => ValD::Fonts(vec![(true, format!("upload-{}.woff2", (i + salt) % files)), (false, "system-ui".to_string()), (true, format!("upload-{}.woff2", (i + salt + 1) % files))]),
            _ => ValD::Text(format!("#{:06x}ff", (i * 2_654_435 + salt) & 0xff_ffff)),
        };
        (key, v)
    }).collect()
}
fn smoke_theme(n: usize, files: usize, bgs: usize) -> (ThemeD, Vec<ImageD>, Vec<RefD>) {
    let images: Vec<ImageD> = (0..bgs).map(|i| ImageD { name: format!("upload-bg-{i}.png"), file: format!("{:016x}.webp", i * 104_729 + 1), range: if i % 2 == 0 { Some((3, 250)) } else { None } }).collect();
    let refs: Vec<RefD> = (0..files).map(|i| RefD { file: format!("upload-{i}.woff2"), id: format!("{:016x}", (i / 2) * 15_485_863 + 7), font: smoke_font(i) }).collect();
    let theme = ThemeD {
        name: "Midnight 테마".to_string(), values: smoke_values(n, files, 0), light: smoke_values(n / 2, files, 1), dark: smoke_values(n / 2, files, 2),
        bgs: (0..bgs).map(|i| BgD { area: [3, 0, 2, 1, 4][i % 5], image: Some(if i == 3 { String::new() } else { format!("upload-bg-{i}.png") }), opacity: 0.85,
            fit: i % 4, pos: i % 5, blur: (i * 2) as f64, range: None }).collect(),
        fonts: Vec::new(), icons: Some(IconsD { file: "0123456789abcdef.json".to_string(), count: 120, sources: Vec::new() }),
    };
    (theme, images, refs)
}
fn smoke_icons(n: usize) -> Option<IconsD> {
    Some(IconsD { file: "0123456789abcdef.json".to_string(), count: n as i64 * 12, sources: (0..n).map(|i| SrcD { license: i % 7,
        source: if i % 3 == 0 { None } else { Some(format!("https://icons.example.test/pack-{i}")) }, notice: if i % 2 == 0 { Some(format!("{:016x}", i * 31)) } else { None } }).collect() })
}

fn smoke(rounds: usize) {
    // rewrite_refs S: 8 values (+4 light, +4 dark), 2 font files, 2 backgrounds, 100000 calls in batches of 1000.
    let (st, si, sr) = smoke_theme(8, 2, 2);
    let (simages, srefs) = (images(&si), refs(&sr));
    cell("rewrite_refs S", rounds, || batched(100_000, 1000, |_| theme(&st), |t| rewrite(t, &simages, &srefs), size));
    // rewrite_refs M: 142 values (+71 light, +71 dark), 4 font files, 5 backgrounds (one target), 10000 calls in batches of 100.
    let (mt, mi, mr) = smoke_theme(142, 4, 5);
    let (mimages, mrefs) = (images(&mi), refs(&mr));
    cell("rewrite_refs M", rounds, || batched(10_000, 100, |_| theme(&mt), |t| rewrite(t, &mimages, &mrefs), size));
    // rewrite_icon_source S: 50 notices, 1000000 calls in batches of 10000.
    let nl: Vec<(String, String)> = (0..50).map(|i| (format!("{:016x}", i * 31), format!("{:016x}.txt", i * 977))).collect();
    let nots = notices(&nl);
    let sources: Vec<SrcD> = smoke_icons(50).unwrap().sources;
    cell("icon_source S", rounds, || batched(1_000_000, 10_000, |k| src(&sources[k % 50]), |s| icon(s, &nots), src_size));
    // rebuild_licenses S: 4 fonts + 5 icon sources, 1000000 calls; M: 4 fonts + 50 icon sources, 100000 calls.
    let fonts: Vec<(String, FontD)> = (0..4).map(|i| (format!("{:016x}", i * 15_485_863 + 7), smoke_font(i))).collect();
    let d = defs(&fonts);
    let (is, im) = (icons(&smoke_icons(5)), icons(&smoke_icons(50)));
    cell("licenses S", rounds, || batched(1_000_000, 10_000, |_| (), |()| lic(&d, &is), lics_size));
    cell("licenses M", rounds, || batched(100_000, 1000, |_| (), |()| lic(&d, &im), lics_size));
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
