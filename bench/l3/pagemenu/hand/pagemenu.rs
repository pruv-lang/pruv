// LMAP-DS hand Rust: Lair 74dc1179 src/desktop/browser/page-menu.ts `MENU_TEXT_LIMIT` (l12), `HUMAN_BASIS_MS` (l14),
// `LINK_LIMIT` (l16), `humanBasisValid` (l24), `sameMenuLayout` (l30), `webUrl` (l49), `pageMenuFacts` (l56) and
// `pageMenuItems` (l67). Bytes of a UTF-8 `&str`, no `encode_utf16`, no regex, no `str::trim` (it differs from JS
// `trim()`: U+0085 yes, U+FEFF no). Each fn has its twin in ../root.pruv in the same order.

// Selection text kept in the record (UTF-16 units).
pub fn menu_text_limit() -> i64 {
    10_000
}

// How long a human right-click basis stays valid (ms).
pub fn human_basis_ms() -> i64 {
    1000
}

// Link address kept in the record (UTF-16 units).
pub fn link_limit() -> i64 {
    4096
}

// humanBasisValid(basis, doc, humanGen, now): `basis !== null` is `present`, the record fields are flat params.
pub fn human_basis_valid(present: i64, basis_doc: i64, basis_gen: i64, basis_at: i64, doc: i64, human_gen: i64, now: i64) -> i64 {
    if present != 0 && basis_doc == doc && basis_gen == human_gen && now - basis_at <= human_basis_ms() {
        return 1;
    }
    0
}

// sameMenuLayout(a, b): the four integer fields equal and `Math.abs(a.factor - b.factor) <= 0.001` (NaN is false).
pub fn same_layout(ax: i64, ay: i64, aw: i64, ah: i64, bx: i64, by: i64, bw: i64, bh: i64, factor_a: f64, factor_b: f64) -> i64 {
    if ax == bx && ay == by && aw == bw && ah == bh && (factor_a - factor_b).abs() <= 0.001 {
        return 1;
    }
    0
}

// ASCII lower case of a byte (a regex `/i` without `u` folds no non-ASCII char onto an ASCII one).
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// webUrl(value): `/^https?:\/\//i` as a byte prefix check.
pub fn web_url(value: &str) -> i64 {
    let b = value.as_bytes();
    let n = b.len();
    if n < 7 || lower(b[0]) != 104 || lower(b[1]) != 116 || lower(b[2]) != 116 || lower(b[3]) != 112 {
        return 0;
    }
    let mut i = 4;
    if lower(b[4]) == 115 {
        i = 5;
    }
    if i + 3 <= n && b[i] == 58 && b[i + 1] == 47 && b[i + 2] == 47 {
        return 1;
    }
    0
}

// Units a byte adds (copied unchanged from bench/l3/chunks `width`): 0 for a continuation byte (128..=191), 2 for a
// 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> i64 {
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
pub fn link_kept(link: &str) -> i64 {
    let b = link.as_bytes();
    let n = b.len();
    if n == 0 {
        return 0;
    }
    if n as i64 <= link_limit() {
        return 1;
    }
    let mut units: i64 = 0;
    let mut i = 0;
    while i < n {
        units += width(b[i]);
        if units > link_limit() {
            return 0;
        }
        i += 1;
    }
    1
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

// pageMenuFacts' selection: `trimmed = selectionText.trim()`, `trimmed.slice(0, MENU_TEXT_LIMIT)` as a byte range
// `start * 2^32 + end` of `text` (-1 when the trimmed text is empty); the host slices once. The cut stops before the
// first char that would pass the limit (a 4-byte char that would split stops before it: KD-1).
pub fn selection_range(text: &str) -> i64 {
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
        return -1;
    }
    let mut units: i64 = 0;
    let mut i = a;
    while i < e {
        let u = width(b[i]);
        if units + u > menu_text_limit() {
            break;
        }
        units += u;
        i += 1;
    }
    a as i64 * 4294967296 + i as i64
}

// pageMenuItems(facts, state): the `PreviewPageMenuItem` codes (src/shared/preview-tab.ts PREVIEW_PAGE_MENU_ITEMS
// order: link-new-tab 0, link-copy 1, image-save 2, image-copy 3, selection-copy 4, selection-to-chat 5, back 6,
// forward 7, reload 8, find 9, inspect 10) of the items present, in order. Facts are flags: `has_link` = link_kept,
// `link_web` = web_url(link), `has_image_url` = facts.image, `has_image` = facts.hasImage, `has_selection` =
// selection_range >= 0.
pub fn page_menu_items(has_link: i64, link_web: i64, has_image_url: i64, has_image: i64, has_selection: i64, can_back: i64, can_forward: i64, human_download: i64) -> Vec<i64> {
    let mut items: Vec<i64> = Vec::new();
    if has_link != 0 {
        if link_web != 0 {
            items.push(0);
        }
        items.push(1);
    }
    if has_image_url != 0 && human_download != 0 {
        items.push(2);
    }
    if has_image != 0 {
        items.push(3);
    }
    if has_selection != 0 {
        items.push(4);
        items.push(5);
    }
    if can_back != 0 {
        items.push(6);
    }
    if can_forward != 0 {
        items.push(7);
    }
    items.push(8);
    items.push(9);
    items.push(10);
    items
}
