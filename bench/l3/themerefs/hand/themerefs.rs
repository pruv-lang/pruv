//! LMAP-WC hand Rust: theme package reference rewrite and license rows.
//! Lair 9c8d6e0f8 src/logic/theme-package.ts `rewriteThemePackageReferences` 235-260, `rewriteThemePackageIconSource`
//! 262-266, `rebuildThemePackageLicenses` 268-278. Types follow bench/l3/themefile (LMAP-VU); `notice_path` is copied
//! from bench/l3/themepkg (LMAP-SJ).
#![allow(dead_code)]
use std::collections::HashMap;

// ---------------------------------------------------------------- copied types (themefile, LMAP-VU)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos { Center, Top, Bottom, Left, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Cover, Contain, Tile, Center }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area { Window, Sidebar, Chat, Panel, Target }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontKind { Local, File }
#[derive(Clone, PartialEq, Debug)]
pub struct FontEntry { pub kind: FontKind, pub name: String }
#[derive(Clone, PartialEq, Debug)]
pub enum Value { Text(String), Num(f64), Fonts(Vec<FontEntry>) }
/// `[min, max]` image channel range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Range { pub lo: u8, pub hi: u8 }
/// ThemeFontFile.notice: absent, null or a font id.
#[derive(Clone, PartialEq, Debug)]
pub enum Notice { Absent, Null, Id(String) }
/// ThemeFontFile (theme-catalog.ts:243).
#[derive(Clone, PartialEq, Debug)]
pub struct FontFile { pub file: String, pub family: String, pub weight: f64, pub style: String, pub license: String, pub source: String, pub notice: Notice }
/// THEME_ICON_LICENSES (theme-catalog.ts:207).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconLicense { Mit, Isc, Apache2, Ofl11, Cc0, User, Own }
/// ThemeIconSource (theme-catalog.ts:228).
#[derive(Clone, PartialEq, Debug)]
pub struct IconSource { pub license: IconLicense, pub source: Option<String>, pub notice: Option<String> }
/// ThemeIconsRef (theme-catalog.ts:232).
#[derive(Clone, PartialEq, Debug)]
pub struct Icons { pub file: String, pub count: i64, pub sources: Vec<IconSource> }

// ---------------------------------------------------------------- this bundle's records
/// One theme background (ThemeBackground without `source`: area backgrounds never hold it, theme-values.ts:231).
#[derive(Clone, PartialEq, Debug)]
pub struct AreaBg { pub area: Area, pub image: Option<String>, pub opacity: f64, pub fit: Fit, pub position: Pos, pub blur: f64, pub range: Option<Range> }
#[derive(Clone, PartialEq, Debug)]
pub struct FontDef { pub id: String, pub font: FontFile }
/// ThemePackageTheme: value maps in Object.entries order, backgrounds by area, fonts in Object.entries order.
#[derive(Clone, PartialEq, Debug)]
pub struct Theme {
    pub name: String, pub values: Vec<(String, Value)>, pub light: Vec<(String, Value)>, pub dark: Vec<(String, Value)>,
    pub backgrounds: Vec<AreaBg>, pub fonts: Vec<FontDef>, pub icons: Option<Icons>,
}
/// refs.images entry (name -> { file, range? }), in insertion order.
#[derive(Clone, PartialEq, Debug)]
pub struct ImageRef { pub name: String, pub file: String, pub range: Option<Range> }
/// refs.fonts entry (file -> { id, font }), in insertion order.
#[derive(Clone, PartialEq, Debug)]
pub struct FontRef { pub file: String, pub id: String, pub font: FontFile }
/// refs.iconNotices entry (name -> file), in insertion order.
#[derive(Clone, PartialEq, Debug)]
pub struct NoticeRef { pub name: String, pub file: String }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LicKind { Font, Icons }
/// ThemePackageLicense row.
#[derive(Clone, PartialEq, Debug)]
pub struct License { pub kind: LicKind, pub name: String, pub count: Option<i64>, pub license: String, pub source: String, pub notice: Option<String> }

// ---------------------------------------------------------------- copied callee (themepkg, LMAP-SJ)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeKind { Font, Icon }
pub fn notice_path(kind: NoticeKind, id: &str) -> String {
    match kind {
        NoticeKind::Font => {
            let mut out = String::with_capacity(id.len() + 24);
            out.push_str("theme/fonts/");
            out.push_str(id);
            out.push_str(".license.txt");
            out
        }
        NoticeKind::Icon => {
            let mut out = String::with_capacity(id.len() + 20);
            out.push_str("theme/icons-notices/");
            out.push_str(id);
            out
        }
    }
}

/// THEME_BG_AREAS (theme-catalog.ts:130).
fn bg_area(i: usize) -> Area {
    match i { 0 => Area::Window, 1 => Area::Sidebar, 2 => Area::Chat, _ => Area::Panel }
}
const BG_AREAS: usize = 4;

fn icon_license_text(l: IconLicense) -> &'static str {
    match l {
        IconLicense::Mit => "MIT", IconLicense::Isc => "ISC", IconLicense::Apache2 => "Apache-2.0", IconLicense::Ofl11 => "OFL-1.1",
        IconLicense::Cc0 => "CC0-1.0", IconLicense::User => "user", IconLicense::Own => "own",
    }
}

// ---------------------------------------------------------------- rewriteThemePackageReferences (235-260)
/// Output fonts: per canonical ref (the first ref with that font id) its slot (first place), and per slot the last
/// ref index (last value).
struct Picked { slot: Vec<Option<usize>>, refs: Vec<usize> }

/// `rewrite` (237-250): keep every non-list value; a font list whose file entries all resolve is kept with each file
/// entry renamed to its font id (recording the font), any unresolved entry drops the whole key.
fn rewrite_map(map: &mut Vec<(String, Value)>, fonts: &[FontRef], by_file: &HashMap<&str, usize>, canon: &[usize], picked: &mut Picked) {
    map.retain_mut(|(_, value)| {
        let list = match value { Value::Fonts(list) => list, _ => return true };
        for e in list.iter() {
            if e.kind == FontKind::File && !by_file.contains_key(e.name.as_str()) { return false; }
        }
        for e in list.iter_mut() {
            if e.kind == FontKind::Local { continue; }
            let r = by_file[e.name.as_str()];
            let c = canon[r];
            match picked.slot[c] {
                Some(s) => picked.refs[s] = r,
                None => { picked.slot[c] = Some(picked.refs.len()); picked.refs.push(r); }
            }
            e.name.clear();
            e.name.push_str(&fonts[r].id);
        }
        true
    });
}

pub fn rewrite_refs(mut theme: Theme, images: &[ImageRef], fonts: &[FontRef]) -> Theme {
    let mut by_file: HashMap<&str, usize> = HashMap::with_capacity(fonts.len());
    let mut by_id: HashMap<&str, usize> = HashMap::with_capacity(fonts.len());
    let mut canon: Vec<usize> = Vec::with_capacity(fonts.len());
    for (i, f) in fonts.iter().enumerate() {
        by_file.insert(&f.file, i);
        match by_id.get(f.id.as_str()) {
            Some(&c) => canon.push(c),
            None => { by_id.insert(&f.id, i); canon.push(i); }
        }
    }
    let mut picked = Picked { slot: vec![None; fonts.len()], refs: Vec::new() };
    rewrite_map(&mut theme.values, fonts, &by_file, &canon, &mut picked);
    rewrite_map(&mut theme.light, fonts, &by_file, &canon, &mut picked);
    rewrite_map(&mut theme.dark, fonts, &by_file, &canon, &mut picked);

    let mut by_name: HashMap<&str, usize> = HashMap::with_capacity(images.len());
    for (i, im) in images.iter().enumerate() { by_name.insert(&im.name, i); }
    let mut old = std::mem::take(&mut theme.backgrounds);
    let mut backgrounds: Vec<AreaBg> = Vec::with_capacity(BG_AREAS);
    for a in 0..BG_AREAS {
        let area = bg_area(a);
        let Some(at) = old.iter().position(|b| b.area == area) else { continue };
        let mut bg = old.remove(at);
        let name = match &bg.image { Some(n) if !n.is_empty() => n, _ => { backgrounds.push(bg); continue } };
        let Some(&r) = by_name.get(name.as_str()) else { continue };
        let image = &images[r];
        bg.image = Some(image.file.clone());
        if image.range.is_some() { bg.range = image.range; }
        backgrounds.push(bg);
    }
    theme.backgrounds = backgrounds;

    let mut out: Vec<FontDef> = Vec::with_capacity(picked.refs.len());
    for &r in &picked.refs {
        let f = &fonts[r];
        out.push(FontDef { id: f.id.clone(), font: f.font.clone() });
    }
    theme.fonts = out;
    theme
}

// ---------------------------------------------------------------- rewriteThemePackageIconSource (262-266)
pub fn rewrite_icon_source(mut source: IconSource, notices: &[NoticeRef]) -> IconSource {
    // One lookup per call: walk the refs from the end (the last `Map.set` of a name wins) instead of building a map.
    let file = match &source.notice {
        Some(n) if !n.is_empty() => notices.iter().rev().find(|r| r.name == *n).map(|r| r.file.as_str()),
        _ => None,
    };
    source.notice = match file { Some(f) if !f.is_empty() => Some(f.to_string()), _ => None };
    source
}

// ---------------------------------------------------------------- rebuildThemePackageLicenses (268-278)
pub fn rebuild_licenses(fonts: &[FontDef], icons: &Option<Icons>) -> Vec<License> {
    let n = match icons { Some(i) => i.sources.len(), None => 0 };
    let mut out: Vec<License> = Vec::with_capacity(fonts.len() + n);
    for d in fonts {
        let notice = match &d.font.notice { Notice::Id(s) if !s.is_empty() => Some(notice_path(NoticeKind::Font, &d.id)), _ => None };
        out.push(License { kind: LicKind::Font, name: d.font.family.clone(), count: None, license: d.font.license.clone(), source: d.font.source.clone(), notice });
    }
    if let Some(icons) = icons {
        for s in &icons.sources {
            let notice = match &s.notice { Some(n) if !n.is_empty() => Some(notice_path(NoticeKind::Icon, n)), _ => None };
            let source = match &s.source { Some(t) => t.clone(), None => String::new() };
            out.push(License { kind: LicKind::Icons, name: icons.file.clone(), count: Some(icons.count), license: icon_license_text(s.license).to_string(), source, notice });
        }
    }
    out
}
