// LMAP-DS / LMAP-ZB hand Rust: Lair dc75b4738 src/desktop/browser/page-menu.ts `MENU_TEXT_LIMIT` (l12), `HUMAN_BASIS_MS` (l14),
// `LINK_LIMIT` (l16), `humanBasisValid` (l24), `sameMenuLayout` (l30), `webUrl` (l49), `pageMenuFacts` (l56) and
// `pageMenuItems` (l67), plus src/shared/preview-tab.ts `PREVIEW_PAGE_MENU_ITEMS` (l255) as `MenuItem`. Bytes of a UTF-8 `&str`, no `encode_utf16`, no regex, no `str::trim` (it differs from JS
// `trim()`: U+0085 yes, U+FEFF no). Each fn has its twin in ../root.pruv in the same order.

// The record a human right click leaves (`kind` is not read).
#[derive(Clone, Copy)]
pub struct Basis {
    pub doc: i64,
    pub human_gen: i64,
    pub at: i64,
}

// View placement (window DIP) and the real zoom factor.
#[derive(Clone, Copy)]
pub struct MenuLayout {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub factor: f64,
}

// A byte range of a text.
#[derive(Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

// pageMenuFacts' result: `link` / `image` say the text is kept, `selection` is the range the host slices.
#[derive(Clone, Copy)]
pub struct Facts {
    pub link: bool,
    pub link_web: bool,
    pub image: bool,
    pub has_image: bool,
    pub selection: Option<Span>,
}

#[derive(Clone, Copy)]
pub struct NavState {
    pub can_back: bool,
    pub can_forward: bool,
    pub human_download: bool,
}

// PREVIEW_PAGE_MENU_ITEMS, in its order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuItem {
    LinkNewTab,
    LinkCopy,
    ImageSave,
    ImageCopy,
    SelectionCopy,
    SelectionToChat,
    Back,
    Forward,
    Reload,
    Find,
    Inspect,
}

// Selection text kept in the record (UTF-16 units).
pub fn menu_text_limit() -> usize {
    10_000
}

// How long a human right-click basis stays valid (ms).
pub fn human_basis_ms() -> i64 {
    1000
}

// Link address kept in the record (UTF-16 units).
pub fn link_limit() -> usize {
    4096
}

// humanBasisValid(basis, doc, humanGen, now): `basis !== null` is `Some`.
pub fn human_basis_valid(basis: Option<Basis>, doc: i64, human_gen: i64, now: i64) -> bool {
    match basis {
        None => false,
        Some(b) => b.doc == doc && b.human_gen == human_gen && now - b.at <= human_basis_ms(),
    }
}

// sameMenuLayout(a, b): the four integer fields equal and `Math.abs(a.factor - b.factor) <= 0.001` (NaN is false).
pub fn same_layout(a: &MenuLayout, b: &MenuLayout) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height && (a.factor - b.factor).abs() <= 0.001
}

// ASCII lower case of a byte (a regex `/i` without `u` folds no non-ASCII char onto an ASCII one).
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// webUrl(value): `/^https?:\/\//i` as a byte prefix check.
pub fn web_url(value: &str) -> bool {
    let b = value.as_bytes();
    let n = b.len();
    if n < 7 || lower(b[0]) != 104 || lower(b[1]) != 116 || lower(b[2]) != 116 || lower(b[3]) != 112 {
        return false;
    }
    let mut i = 4;
    if lower(b[4]) == 115 {
        i = 5;
    }
    i + 3 <= n && b[i] == 58 && b[i + 1] == 47 && b[i + 2] == 47
}

// Units a byte adds (copied unchanged from bench/l3/chunks `width`): 0 for a continuation byte (128..=191), 2 for a
// 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// pageMenuFacts' link: `linkURL && linkURL.length <= LINK_LIMIT`. A text of at most LINK_LIMIT bytes has at most as
// many units; else the units are counted, stopping once past the limit.
pub fn link_kept(link: &str) -> bool {
    let b = link.as_bytes();
    let n = b.len();
    if n == 0 {
        return false;
    }
    if n <= link_limit() {
        return true;
    }
    let mut units: usize = 0;
    let mut i = 0;
    while i < n {
        units += width(b[i]);
        if units > link_limit() {
            return false;
        }
        i += 1;
    }
    true
}

// JS `\s` / `trim()` at byte `i` (copied unchanged from bench/l3/tailtext `space_at`): the byte length of the char
// there if it is one of TAB, LF, VT, FF, CR, SP, U+00A0, U+1680, U+2000..=U+200A, U+2028, U+2029, U+202F, U+205F,
// U+3000, U+FEFF, else 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if c < 128 {
        if c == 32 || (c >= 9 && c <= 13) {
            return 1;
        }
        return 0;
    }
    if c == 0xC2 {
        if i + 1 < n && s[i + 1] == 0xA0 {
            return 2;
        }
        return 0;
    }
    if i + 2 >= n {
        return 0;
    }
    let d = s[i + 1];
    let e = s[i + 2];
    if c == 0xE2 {
        if d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF) {
            return 3;
        }
        if d == 0x81 && e == 0x9F {
            return 3;
        }
        return 0;
    }
    if (c == 0xE1 && d == 0x9A && e == 0x80) || (c == 0xE3 && d == 0x80 && e == 0x80) || (c == 0xEF && d == 0xBB && e == 0xBF) {
        return 3;
    }
    0
}

// The byte length of the `trim()` space that ends at byte `e` and starts at or after `a` (0 for none): a 1-byte one
// at `e-1`, U+00A0 at `e-2`, a 3-byte one at `e-3`.
fn space_before(s: &[u8], a: usize, e: usize) -> usize {
    let c = s[e - 1];
    if c < 128 {
        if c == 32 || (c >= 9 && c <= 13) {
            return 1;
        }
        return 0;
    }
    if e - a >= 2 && s[e - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if e - a >= 3 && space_at(s, e - 3) == 3 {
        return 3;
    }
    0
}

// pageMenuFacts' selection: `trimmed = selectionText.trim()`, `trimmed.slice(0, MENU_TEXT_LIMIT)` as a byte range of
// `text` (None when the trimmed text is empty); the host slices once. The cut stops before the first char that would
// pass the limit (a 4-byte char that would split stops before it: KD-1).
pub fn selection_range(text: &str) -> Option<Span> {
    let b = text.as_bytes();
    let n = b.len();
    let mut a = 0;
    while a < n {
        let w = space_at(b, a);
        if w == 0 {
            break;
        }
        a += w;
    }
    let mut e = n;
    while e > a {
        let w = space_before(b, a, e);
        if w == 0 {
            break;
        }
        e -= w;
    }
    if a == e {
        return None;
    }
    let mut units: usize = 0;
    let mut i = a;
    while i < e {
        let u = width(b[i]);
        if units + u > menu_text_limit() {
            break;
        }
        units += u;
        i += 1;
    }
    Some(Span { start: a, end: i })
}

// pageMenuFacts(params): the link is kept up to LINK_LIMIT units, the image address only for an image that is a web
// address.
pub fn page_menu_facts(link_url: &str, src_url: &str, media_type: &str, selection_text: &str) -> Facts {
    let link = link_kept(link_url);
    let has_image = media_type == "image";
    Facts {
        link,
        link_web: link && web_url(link_url),
        image: has_image && web_url(src_url),
        has_image,
        selection: selection_range(selection_text),
    }
}

// The position of an item in PREVIEW_PAGE_MENU_ITEMS.
pub fn menu_rank(item: MenuItem) -> usize {
    match item {
        MenuItem::LinkNewTab => 0,
        MenuItem::LinkCopy => 1,
        MenuItem::ImageSave => 2,
        MenuItem::ImageCopy => 3,
        MenuItem::SelectionCopy => 4,
        MenuItem::SelectionToChat => 5,
        MenuItem::Back => 6,
        MenuItem::Forward => 7,
        MenuItem::Reload => 8,
        MenuItem::Find => 9,
        MenuItem::Inspect => 10,
    }
}

// pageMenuItems(facts, state): the items present, in order.
pub fn page_menu_items(facts: &Facts, state: NavState) -> Vec<MenuItem> {
    let mut items: Vec<MenuItem> = Vec::new();
    if facts.link {
        if facts.link_web {
            items.push(MenuItem::LinkNewTab);
        }
        items.push(MenuItem::LinkCopy);
    }
    if facts.image && state.human_download {
        items.push(MenuItem::ImageSave);
    }
    if facts.has_image {
        items.push(MenuItem::ImageCopy);
    }
    if facts.selection.is_some() {
        items.push(MenuItem::SelectionCopy);
        items.push(MenuItem::SelectionToChat);
    }
    if state.can_back {
        items.push(MenuItem::Back);
    }
    if state.can_forward {
        items.push(MenuItem::Forward);
    }
    items.push(MenuItem::Reload);
    items.push(MenuItem::Find);
    items.push(MenuItem::Inspect);
    items
}
