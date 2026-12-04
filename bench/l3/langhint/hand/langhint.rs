// LMAP-S hand Rust (written first): Lair 657ef63e desktop/browser/accept-language.ts chromeAcceptLanguages,
// desktop/browser/client-hints.ts parseAcceptCh (+ HIGH_ENTROPY_HINT_NAMES), shared/web-sources.ts hostWithin.
// Byte loops for the regexes, `includes` / `some` and the `add` closure. ASCII trim and ASCII case mapping
// (KD-1 in README.md: JS maps Unicode).

// ---------------------------------------------------------------- byte classes
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn is_alpha(b: u8) -> bool { (b >= 65 && b <= 90) || (b >= 97 && b <= 122) }
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
fn is_sep(b: u8) -> bool { b == 45 || b == 95 }
fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }
fn upper(b: u8) -> u8 { if b >= 97 && b <= 122 { b - 32 } else { b } }
fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b as u16 == a as u16 + 32) || (!is_upper(a) && b == a) }

// ---------------------------------------------------------------- hostWithin
// lower(h[i + k]) == s[j + k] for k < n
fn eq_lower(h: &[u8], i: i64, s: &[u8], j: i64, n: i64) -> bool {
    let mut k: i64 = 0;
    while k < n {
        if !lower_is(h[(i + k) as usize], s[(j + k) as usize]) {
            return false;
        }
        k += 1;
    }
    true
}

// h === site || h.endsWith(`.${site}`) with h = host.toLowerCase()
fn site_hit(host: &str, site: &str) -> bool {
    let h = host.as_bytes();
    let s = site.as_bytes();
    let n = h.len() as i64;
    let m = s.len() as i64;
    if n == m && eq_lower(h, 0, s, 0, m) {
        return true;
    }
    n > m && h[(n - m - 1) as usize] == 46 && eq_lower(h, n - m, s, 0, m)
}

pub fn host_within(host: &str, sites: &Vec<String>) -> bool {
    let mut i: i64 = 0;
    while i < sites.len() as i64 {
        if site_hit(host, &sites[i as usize]) {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- chromeAcceptLanguages
pub struct Tag { text: String, lang: i64, parts: i64 }

// s.push_str(&t[lo..hi]) with ASCII upper case lowered (non-ASCII runs copied as they are)
fn push_lower(mut s: String, t: &str, lo: i64, hi: i64) -> String {
    let b = t.as_bytes();
    let mut j: i64 = lo;
    while j < hi {
        if is_upper(b[j as usize]) {
            s.push(lower(b[j as usize]) as char);
            j += 1;
        } else {
            let r = j;
            while j < hi && !is_upper(b[j as usize]) {
                j += 1;
            }
            s.push_str(&t[r as usize..j as usize]);
        }
    }
    s
}

// /^([a-z]{2}|\d{3})$/i on t[lo..hi]
fn upper_subtag(b: &[u8], lo: i64, hi: i64) -> bool {
    (hi - lo == 2 && is_alpha(b[lo as usize]) && is_alpha(b[(lo + 1) as usize]))
        || (hi - lo == 3 && is_digit(b[lo as usize]) && is_digit(b[(lo + 1) as usize]) && is_digit(b[(lo + 2) as usize]))
}

// raw.trim().replace(/_/g, '-').split('-').filter(Boolean), the first part lowered, the others upper-cased when 2
// letters or 3 digits, joined with '-'. `lang` = length of the lowered first part, `parts` = count of parts.
fn lang_tag(raw: &str) -> Tag {
    let b = raw.as_bytes();
    let mut lo: i64 = 0;
    let mut hi: i64 = b.len() as i64;
    while lo < hi && is_space(b[lo as usize]) {
        lo += 1;
    }
    while hi > lo && is_space(b[(hi - 1) as usize]) {
        hi -= 1;
    }
    let mut text = String::with_capacity((hi - lo) as usize);
    let mut lang: i64 = 0;
    let mut parts: i64 = 0;
    let mut k: i64 = lo;
    while k < hi {
        if is_sep(b[k as usize]) {
            k += 1;
            continue;
        }
        let start = k;
        while k < hi && !is_sep(b[k as usize]) {
            k += 1;
        }
        if parts == 0 {
            text = push_lower(text, raw, start, k);
            lang = text.len() as i64;
        } else {
            text.push('-');
            if upper_subtag(b, start, k) {
                let mut q = start;
                while q < k {
                    text.push(upper(b[q as usize]) as char);
                    q += 1;
                }
            } else {
                text.push_str(&raw[start as usize..k as usize]);
            }
        }
        parts += 1;
    }
    Tag { text, lang, parts }
}

// the `add` closure: push when not already in tags
fn add(mut tags: Vec<String>, tag: String) -> Vec<String> {
    let mut i: i64 = 0;
    while i < tags.len() as i64 {
        if tags[i as usize] == tag {
            return tags;
        }
        i += 1;
    }
    tags.push(tag);
    tags
}

// String::from(&t[..n]): the lowered first part of a tag
fn base_of(t: &str, n: i64) -> String {
    String::from(&t[..n as usize])
}

// pendingBase !== lang where lang = t[0..n]
fn same_base(pending: &str, t: &str, n: i64) -> bool {
    pending.len() as i64 == n && pending.as_bytes()[..n as usize] == t.as_bytes()[..n as usize]
}

// t === 'en' || t.startsWith('en-')
fn is_en(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 2 && b[0] == 101 && b[1] == 110 && (b.len() == 2 || b[2] == 45)
}

pub fn chrome_accept_languages(preferred: &Vec<String>) -> String {
    let mut tags: Vec<String> = Vec::new();
    let mut pending = String::new();
    let mut i: i64 = 0;
    while i < preferred.len() as i64 {
        if preferred[i as usize].len() as i64 > 1 << 39 {
            i += 1;
            continue;
        }
        let mut tag = lang_tag(&preferred[i as usize]);
        i += 1;
        if tag.parts == 0 {
            continue;
        }
        if pending.len() > 0 && !same_base(&pending, &tag.text, tag.lang) {
            tags = add(tags, pending);
        }
        pending = String::new();
        if tag.parts == 1 {
            tags = add(tags, std::mem::replace(&mut tag.text, String::new()));
            continue;
        }
        pending = base_of(&tag.text, tag.lang);
        tags = add(tags, std::mem::replace(&mut tag.text, String::new()));
    }
    if pending.len() > 0 {
        tags = add(tags, pending);
    }
    let mut en = false;
    let mut k: i64 = 0;
    while k < tags.len() as i64 {
        if is_en(&tags[k as usize]) {
            en = true;
            break;
        }
        k += 1;
    }
    if !en {
        tags = add(tags, String::from("en-US"));
        tags = add(tags, String::from("en"));
    }
    let mut out = String::new();
    let mut j: i64 = 0;
    while j < tags.len() as i64 {
        if out.len() as i64 + tags[j as usize].len() as i64 + 1 > 1 << 40 {
            return out;
        }
        if j > 0 {
            out.push_str(",");
        }
        out = push_text(out, &tags[j as usize]);
        j += 1;
    }
    out
}

// ---------------------------------------------------------------- parseAcceptCh
// value.split(','), each part trimmed, one leading and one trailing `"` dropped, lowered, kept when it is one of
// HIGH_ENTROPY_HINT_NAMES and not already in names.
fn parse_accept_ch(value: &str) -> Vec<String> {
    let names: [&str; 7] = [
        "sec-ch-ua-arch",
        "sec-ch-ua-bitness",
        "sec-ch-ua-full-version",
        "sec-ch-ua-full-version-list",
        "sec-ch-ua-model",
        "sec-ch-ua-platform-version",
        "sec-ch-ua-wow64",
    ];
    let b = value.as_bytes();
    let n = b.len() as i64;
    let mut out: Vec<String> = Vec::new();
    let mut start: i64 = 0;
    while start <= n {
        let mut end = start;
        while end < n && b[end as usize] != 44 {
            end += 1;
        }
        let mut lo = start;
        let mut hi = end;
        start = end + 1;
        while lo < hi && is_space(b[lo as usize]) {
            lo += 1;
        }
        while hi > lo && is_space(b[(hi - 1) as usize]) {
            hi -= 1;
        }
        if lo < hi && b[lo as usize] == 34 {
            lo += 1;
        }
        if hi > lo && b[(hi - 1) as usize] == 34 {
            hi -= 1;
        }
        let mut i: i64 = 0;
        while i < names.len() as i64 {
            if names[i as usize].len() as i64 == hi - lo && eq_lower(b, lo, names[i as usize].as_bytes(), 0, hi - lo) {
                let mut seen = false;
                let mut j: i64 = 0;
                while j < out.len() as i64 {
                    if out[j as usize] == names[i as usize] {
                        seen = true;
                    }
                    j += 1;
                }
                if !seen {
                    out.push(String::from(names[i as usize]));
                }
            }
            i += 1;
        }
    }
    out
}

// driver: the names joined, each followed by `;` (the ends)
pub fn parse_accept_ch_test(value: &str) -> String {
    let names = parse_accept_ch(value);
    let mut s = String::with_capacity(names.len() * 28);
    let mut k: i64 = 0;
    while k < names.len() as i64 {
        if s.len() as i64 + names[k as usize].len() as i64 + 1 > 1 << 40 {
            return s;
        }
        s = push_text(s, &names[k as usize]);
        s.push_str(";");
        k += 1;
    }
    s
}

// s + x (Pruv's contract wrapper around string_push_str)
fn push_text(mut s: String, x: &str) -> String {
    s.push_str(x);
    s
}
