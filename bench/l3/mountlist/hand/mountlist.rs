// LMAP-BR hand Rust (written first): Lair 62c32494 src/backend/system-resources/disks.ts, the disk list parse.
// `LINUX_SKIP_MOUNT` (60) as `skip_mount`, `LINUX_SKIP_FS` (61) as a fixed-table fn + linear find (LMAPBB-G1),
// `unescapeMount` (64), `unescapeLabel` (89), the list parse of `discoverLinux` (67) as `linux_names` / `linux_paths`
// (LMAPAH-G1: one entry per `DiskEntry` field), the df / diskutil regexes of `discoverMac` (25-35, 43) as `mac_*`
// per-line entries and the line parse of `discoverWindows` (53-56) as `windows_names` / `windows_paths`. Commands,
// `readdir` / `readlink`, the TTL cache and `readDisks` stay on the host. The fns are in the same order as root.pruv
// (run.py checks the names). README.md has the rows.
#![allow(dead_code)]

// `p` is `pre` or starts with `pre` + '/': the `(\/|$)` tail of LINUX_SKIP_MOUNT
fn under(p: &str, pre: &str) -> bool {
    let b = p.as_bytes();
    let w = pre.as_bytes();
    if b.len() < w.len() || &b[..w.len()] != w {
        return false;
    }
    return b.len() == w.len() || b[w.len()] == b'/';
}

// LINUX_SKIP_MOUNT.test(path) (l60); `^\/run(?!\/media(\/|$))(\/|$)` is under /run and not under /run/media
pub fn skip_mount(path: &str) -> bool {
    if path.len() < 4 || path.as_bytes()[0] != b'/' {
        return false;
    }
    if under(path, "/boot") || under(path, "/snap") || under(path, "/var/snap") || under(path, "/var/lib/docker")
        || under(path, "/var/lib/snapd") || under(path, "/var/lib/kubelet") || under(path, "/var/lib/containers")
        || under(path, "/sys") || under(path, "/proc") || under(path, "/dev") {
        return true;
    }
    return under(path, "/run") && !under(path, "/run/media");
}

// LINUX_SKIP_FS (l61) in Set order; past the end ''
pub fn skip_fs_entry(i: i64) -> &'static str {
    if i == 0 {
        return "squashfs";
    } else if i == 1 {
        return "tmpfs";
    } else if i == 2 {
        return "devtmpfs";
    } else if i == 3 {
        return "overlay";
    } else if i == 4 {
        return "iso9660";
    } else if i == 5 {
        return "udf";
    } else if i == 6 {
        return "efivarfs";
    } else if i == 7 {
        return "ramfs";
    }
    return "";
}

pub fn skip_fs_count() -> i64 {
    return 8;
}

// LINUX_SKIP_FS.has(fs): one compare per table entry in Set order (LMAPBB-G1; the entries are written out, LMAPBJ-A1)
pub fn skip_fs(fs: &str) -> bool {
    if fs == "squashfs" {
        return true;
    }
    if fs == "tmpfs" {
        return true;
    }
    if fs == "devtmpfs" {
        return true;
    }
    if fs == "overlay" {
        return true;
    }
    if fs == "iso9660" {
        return true;
    }
    if fs == "udf" {
        return true;
    }
    if fs == "efivarfs" {
        return true;
    }
    if fs == "ramfs" {
        return true;
    }
    return false;
}

fn is_octal(c: u8) -> bool {
    return c >= b'0' && c <= b'7';
}

// unescapeMount (l64): `\ooo` -> the code point 0..511 (UTF-8 of it; the TS makes one UTF-16 unit, KD-3)
pub fn unescape_mount(value: &str) -> String {
    let b = value.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 4 <= b.len() && is_octal(b[i + 1]) && is_octal(b[i + 2]) && is_octal(b[i + 3]) {
            out.push_str(&value[from..i]);
            let cp = ((b[i + 1] - b'0') as u32) * 64 + ((b[i + 2] - b'0') as u32) * 8 + (b[i + 3] - b'0') as u32;
            out.push(char::from_u32(cp).unwrap());
            i = i + 4;
            from = i;
        } else {
            i = i + 1;
        }
    }
    out.push_str(&value[from..]);
    return out;
}

// a hex digit's value (either case), else -1
fn hex_value(c: u8) -> i64 {
    if c >= b'0' && c <= b'9' {
        return (c - b'0') as i64;
    }
    if c >= b'a' && c <= b'f' {
        return (c - b'a') as i64 + 10;
    }
    if c >= b'A' && c <= b'F' {
        return (c - b'A') as i64 + 10;
    }
    return -1;
}

// unescapeLabel (l89): `\xhh` (/i) -> U+00hh (one latin1 char per byte: a UTF-8 label becomes mojibake, KD-4)
pub fn unescape_label(value: &str) -> String {
    let b = value.as_bytes();
    let mut out = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 4 <= b.len() && (b[i + 1] == b'x' || b[i + 1] == b'X') && hex_value(b[i + 2]) >= 0
            && hex_value(b[i + 3]) >= 0 {
            out.push_str(&value[from..i]);
            let cp = hex_value(b[i + 2]) * 16 + hex_value(b[i + 3]);
            out.push(char::from_u32(cp as u32).unwrap());
            i = i + 4;
            from = i;
        } else {
            i = i + 1;
        }
    }
    out.push_str(&value[from..]);
    return out;
}

// node:path posix basename(p[a..e]) as a span: trailing '/' dropped, then the part after the last '/'
fn base_span(p: &str, a: usize, e: usize) -> (usize, usize) {
    let b = p.as_bytes();
    let mut hi = e;
    while hi > a && b[hi - 1] == b'/' {
        hi = hi - 1;
    }
    let mut lo = hi;
    while lo > a && b[lo - 1] != b'/' {
        lo = lo - 1;
    }
    return (lo, hi);
}

// labels.get(key): the last label whose target basename is `key` (Map.set: a later label wins), else -1
fn label_index(targets: &[String], key: &str) -> i64 {
    let mut i = targets.len();
    while i > 0 {
        if targets[i - 1] == key {
            return (i - 1) as i64;
        }
        i = i - 1;
    }
    return -1;
}

// the first ' ' in t[a..e], else e
fn space_at(t: &[u8], a: usize, e: usize) -> usize {
    let mut i = a;
    while i < e && t[i] != b' ' {
        i = i + 1;
    }
    return i;
}

// the loop of discoverLinux (l77-84): one item per kept line, its name (want_names) or its path
fn linux_list(text: &str, label_names: &[String], label_targets: &[String], want_names: bool) -> Vec<String> {
    let t = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut a: usize = 0;
    while a <= t.len() {
        let mut e = a;
        while e < t.len() && t[e] != b'\n' {
            e = e + 1;
        }
        // device, rawMount, fs = line.split(' ')
        let s1 = space_at(t, a, e);
        let dev = &text[a..s1];
        let mut keep = s1 < e && dev.starts_with("/dev/");
        let mut s2 = e;
        if keep {
            s2 = space_at(t, s1 + 1, e);
            keep = s2 > s1 + 1;
        }
        if keep && s2 < e {
            let s3 = space_at(t, s2 + 1, e);
            keep = !skip_fs(&text[s2 + 1..s3]);
        }
        if keep {
            keep = !(dev.starts_with("/dev/loop") || dev.starts_with("/dev/ram") || dev.starts_with("/dev/zram"));
        }
        if keep {
            let mount = unescape_mount(&text[s1 + 1..s2]);
            let mut found = false;
            let mut k: usize = 0;
            while k < seen.len() {
                if seen[k] == dev {
                    found = true;
                }
                k = k + 1;
            }
            if !skip_mount(&mount) && !found {
                seen.push(dev);
                if want_names {
                    let (lo, hi) = base_span(text, a, s1);
                    let j = label_index(label_targets, &text[lo..hi]);
                    if j >= 0 {
                        out.push(unescape_label(&label_names[j as usize]));
                    } else {
                        out.push(mount);
                    }
                } else {
                    out.push(mount);
                }
            }
        }
        a = e + 1;
    }
    return out;
}

// discoverLinux names: labels.get(basename(device)) ?? mount; label_targets[i] is the host's basename(readlink) of
// /dev/disk/by-label/<label_names[i]> ('' when readlink failed or gave '')
pub fn linux_names(text: &str, label_names: &[String], label_targets: &[String]) -> Vec<String> {
    return linux_list(text, label_names, label_targets, true);
}

// discoverLinux paths: the unescaped mount
pub fn linux_paths(text: &str) -> Vec<String> {
    let none: Vec<String> = Vec::new();
    return linux_list(text, &none, &none, false);
}

// `\s` as ASCII (KD-2)
fn is_ws(c: u8) -> bool {
    return c == b' ' || (c >= 9 && c <= 13);
}

// the length of a regexp line terminator at t[i] (\n, \r, U+2028, U+2029), else 0
fn term_len(t: &[u8], i: usize) -> usize {
    if t[i] == b'\n' || t[i] == b'\r' {
        return 1;
    }
    if t[i] == 0xE2 && i + 3 <= t.len() && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9) {
        return 3;
    }
    return 0;
}

// the first line terminator in t[i..end], else end
fn line_end(t: &[u8], i: usize, end: usize) -> usize {
    let mut k = i;
    while k < end && term_len(t, k) == 0 {
        k = k + 1;
    }
    return k;
}

// past a run of ASCII digits at i (i itself when none)
fn digits_end(t: &[u8], i: usize) -> usize {
    let mut k = i;
    while k < t.len() && t[k] >= b'0' && t[k] <= b'9' {
        k = k + 1;
    }
    return k;
}

// past a run of whitespace at i
fn ws_end(t: &[u8], i: usize) -> usize {
    let mut k = i;
    while k < t.len() && is_ws(t[k]) {
        k = k + 1;
    }
    return k;
}

// `/^(\/dev\/disk\S+)\s+\d+\s+\d+\s+\d+\s+\d+%\s+(.+)$/.exec(line)?.[2]` (l25); '' when it does not match (a match
// is never '')
pub fn mac_df_mount(line: &str) -> String {
    let t = line.as_bytes();
    if !line.starts_with("/dev/disk") {
        return String::new();
    }
    let mut k: usize = 9;
    while k < t.len() && !is_ws(t[k]) {
        k = k + 1;
    }
    if k == 9 {
        return String::new();
    }
    let mut n: usize = 0;
    while n < 4 {
        let w = ws_end(t, k);
        let d = digits_end(t, w);
        if w == k || d == w {
            return String::new();
        }
        k = d;
        n = n + 1;
    }
    if k >= t.len() || t[k] != b'%' {
        return String::new();
    }
    k = k + 1;
    let w = ws_end(t, k);
    if w == k {
        return String::new();
    }
    // (.+)$ takes the rest after the spaces; when nothing follows, `\s+` gives its last char back
    let mut m = w;
    if w == t.len() {
        if w - k < 2 {
            return String::new();
        }
        m = w - 1;
    }
    if line_end(t, m, t.len()) != t.len() {
        return String::new();
    }
    return line[m..].to_string();
}

// l28: the data volume or a /Volumes/ mount
pub fn mac_wanted(mount: &str) -> bool {
    return mount == "/System/Volumes/Data" || mount.starts_with("/Volumes/");
}

// `/^[ \t]*<key>[ \t]*(.+)$/m.exec(info)?.[1].trim()` as a span of info, (0, 0) when no line matches (the callers
// treat no match and '' the same); trim is ASCII (KD-1)
fn info_value(info: &str, key: &str) -> (usize, usize) {
    let t = info.as_bytes();
    let w = key.as_bytes();
    let mut a: usize = 0;
    loop {
        let e = line_end(t, a, t.len());
        let mut k = a;
        while k < e && (t[k] == b' ' || t[k] == b'\t') {
            k = k + 1;
        }
        if k + w.len() <= e && &t[k..k + w.len()] == w && k + w.len() < e {
            let mut lo = k + w.len();
            let mut hi = e;
            while lo < hi && is_ws(t[lo]) {
                lo = lo + 1;
            }
            while hi > lo && is_ws(t[hi - 1]) {
                hi = hi - 1;
            }
            return (lo, hi);
        }
        if e == t.len() {
            return (0, 0);
        }
        a = e + term_len(t, e);
    }
}

// `w` (lower-case ASCII) at t[at..end], ASCII case folded (/i)
fn fold_at(t: &[u8], at: usize, end: usize, w: &[u8]) -> bool {
    if at + w.len() > end {
        return false;
    }
    let mut k: usize = 0;
    while k < w.len() {
        let mut c = t[at + k];
        if c >= b'A' && c <= b'Z' {
            c = c + 32;
        }
        if c != w[k] {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// l30-33: keep the data volume, or a volume whose diskutil Protocol is set and not `disk image|virtual` (/i);
// `info` is the diskutil output ('' when it failed: `info ?? ''`)
pub fn mac_keep(mount: &str, info: &str) -> bool {
    let (lo, hi) = info_value(info, "Protocol:");
    if mount != "/System/Volumes/Data" && lo == hi {
        return false;
    }
    let t = info.as_bytes();
    let mut i = lo;
    while i < hi {
        if fold_at(t, i, hi, b"disk image") || fold_at(t, i, hi, b"virtual") {
            return false;
        }
        i = i + 1;
    }
    return true;
}

// l34-35 and macSystemName (l43): the data volume is named by `diskutil info /` (system_info) or 'Macintosh HD',
// another by its Volume Name or basename(mount)
pub fn mac_name(mount: &str, info: &str, system_info: &str) -> String {
    if mount == "/System/Volumes/Data" {
        let (lo, hi) = info_value(system_info, "Volume Name:");
        if lo < hi {
            return system_info[lo..hi].to_string();
        }
        return String::from("Macintosh HD");
    }
    let (lo, hi) = info_value(info, "Volume Name:");
    if lo < hi {
        return info[lo..hi].to_string();
    }
    let (blo, bhi) = base_span(mount, 0, mount.len());
    return mount[blo..bhi].to_string();
}

// the flatMap of discoverWindows (l53-56) over `output.split(/\r?\n/)`: per kept line its name (want_names) or path
fn windows_list(output: &str, want_names: bool) -> Vec<String> {
    let t = output.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut a: usize = 0;
    while a <= t.len() {
        let mut e = a;
        while e < t.len() && t[e] != b'\n' {
            e = e + 1;
        }
        let mut hi = e;
        if hi > a && e < t.len() && t[hi - 1] == b'\r' {
            hi = hi - 1;
        }
        // line.trim() (ASCII, KD-1), then /^([A-Za-z]:);(.*)$/
        let mut lo = a;
        while lo < hi && is_ws(t[lo]) {
            lo = lo + 1;
        }
        while hi > lo && is_ws(t[hi - 1]) {
            hi = hi - 1;
        }
        if hi - lo >= 3 && t[lo].is_ascii_alphabetic() && t[lo + 1] == b':' && t[lo + 2] == b';'
            && line_end(t, lo + 3, hi) == hi {
            if want_names {
                if hi > lo + 3 {
                    let mut name = String::with_capacity(hi - lo + 3);
                    name.push_str(&output[lo + 3..hi]);
                    name.push_str(" (");
                    name.push_str(&output[lo..lo + 2]);
                    name.push(')');
                    out.push(name);
                } else {
                    out.push(output[lo..lo + 2].to_string());
                }
            } else {
                let mut path = String::with_capacity(3);
                path.push_str(&output[lo..lo + 2]);
                path.push('\\');
                out.push(path);
            }
        }
        a = e + 1;
    }
    return out;
}

// discoverWindows names: `${label} (${X}:)` or the drive `X:`
pub fn windows_names(output: &str) -> Vec<String> {
    return windows_list(output, true);
}

// discoverWindows paths: `X:\`
pub fn windows_paths(output: &str) -> Vec<String> {
    return windows_list(output, false);
}
