//! LMAP-UA hand Rust: Lair src/server/install.ts and settings.ts (5144fa1c7) decisions: install prefix / bin dir / flag verdicts,
//! the `onPath` test, the `cmdInstall` verdict order, remote settings field normalisation, host id verdicts, default host
//! name. Same types, entries and loops as root.pruv. Texts are UTF-8; bytes are u8, positions usize.

// ------------------------------------------------------------------ JS trim() and posix resolve (copied)
// Copied unchanged from bench/l3/updcheck (`width`, `space_at`, `space_before`, `trimmed` from bench/l3/phonetext, `is_sep`,
// `seg_end`, `is_dotdot`, `norm_spans`, `push_spans`, `resolve_abs` from bench/l3/relocrows) with its `is_absolute`.
/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &t[lo..hi]
}

// ------------------------------------------------------------------ node:path posix resolve of an absolute path
// (bench/l3/relocrows, copied with the helpers it calls)
fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
fn resolve_abs(p: &str) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(p.as_bytes(), false, &mut lo, &mut hi);
    let out = String::from("/");
    push_spans(out, p, &lo, &hi)
}

fn is_absolute(t: &str) -> bool {
    t.as_bytes().first() == Some(&b'/')
}

// ------------------------------------------------------------------ install.ts
/// `FOLDER_PART = /^[A-Za-z0-9._+-]{1,80}$/` (bench/l3/updflow, copied).
fn folder_part(build: &str) -> bool {
    let t = build.as_bytes();
    if t.is_empty() || t.len() > 80 { return false; }
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if !(c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'+' || c == b'-') { return false; }
        i += 1;
    }
    true
}

/// A path the port resolves: absolute and at most 1,000,000 bytes (KD-4: a longer one counts as not absolute).
fn usable(t: &str) -> bool {
    is_absolute(t) && t.len() <= 1_000_000
}

/// posix `join(base, rest)` for a normalized relative `rest` (KD-1: a `base` that is not usable counts as "/").
fn join_under(base: &str, rest: &str) -> String {
    let mut text = String::new();
    if usable(base) { text.push_str(base); }
    text.push('/');
    text.push_str(rest);
    resolve_abs(&text)
}

pub enum Flag { Absent, True, Text(String) }
pub enum FlagOut { Given(String), Bad }

/// `absoluteFlag`: absent gives the fallback as it is; `true` or a relative path is refused; else the resolved path.
/// A path over 1,000,000 bytes is refused (KD-4).
pub fn absolute_flag(v: &Flag, fallback: &str) -> FlagOut {
    match v {
        Flag::Absent => FlagOut::Given(String::from(fallback)),
        Flag::True => FlagOut::Bad,
        Flag::Text(t) => {
            if !usable(t) { return FlagOut::Bad; }
            FlagOut::Given(resolve_abs(t))
        }
    }
}

/// `defaultInstallPrefix`: `$XDG_DATA_HOME/lair-server` when the XDG value is absolute, else `~/.local/share/lair-server`.
pub fn default_prefix(xdg: &Option<String>, home: &str) -> String {
    match xdg {
        Some(x) => {
            if usable(x) { return join_under(x, "lair-server"); }
            join_under(home, ".local/share/lair-server")
        }
        None => join_under(home, ".local/share/lair-server"),
    }
}

/// `defaultBinDir`.
pub fn default_bin_dir(home: &str) -> String {
    join_under(home, ".local/bin")
}

/// The `onPath` test: some non-empty absolute item of `PATH` (split at `sep`) resolves to `bin_dir`.
pub fn on_path(path_env: &str, sep: u8, bin_dir: &str) -> bool {
    let b = path_env.as_bytes();
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i <= b.len() {
        if i == b.len() || b[i] == sep {
            if i > start && path_env.is_char_boundary(start) && path_env.is_char_boundary(i) {
                let item = &path_env[start..i];
                if usable(item) && resolve_abs(item) == bin_dir { return true; }
            }
            start = i + 1;
        }
        i += 1;
    }
    false
}

pub enum Cur { Absent, NotLink, NoTarget, Target(String) }
pub enum Bin { Absent, NotLink, Link(String) }

/// What the host knows when it asks: the flag verdicts, the build info, the verify results and the two link stats.
/// Verify flags the host has not evaluated are passed true (the plan never reads one after an earlier verdict failed).
pub struct InstIn {
    pub uid_root: bool,
    pub prefix_ok: bool,
    pub bin_dir_ok: bool,
    pub has_info: bool,
    pub build: String,
    pub release: String,
    pub root: String,
    pub install_dir: Option<String>,
    pub manifest_ok: bool,
    pub layout_ok: bool,
    pub current: Cur,
    pub target_on_disk: bool,
    pub existing_ok: bool,
    pub reused_ok: bool,
    pub bin: Bin,
    pub prefix: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstBad { Root, BadPrefix, BadBinDir, NoInfo, BadBuild, Manifest, Layout, CurrentNotLink, CurrentNoTarget, OtherVersion, ExistingManifest, ExistingLayout, BinTaken }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { Installed, Verified }
/// The first refused verdict, and what Lair has done before it throws: `copy_tree` / `link_current` stay set when the bin
/// link is the refusal (the copy and the current link come first).
pub struct InstPlan { pub bad: Option<InstBad>, pub copy_tree: bool, pub link_current: bool, pub link_bin: bool, pub action: Action }

fn refused(bad: InstBad) -> InstPlan {
    InstPlan { bad: Some(bad), copy_tree: false, link_current: false, link_bin: false, action: Action::Verified }
}

/// The verdict order of `cmdInstall`.
pub fn install_plan(i: &InstIn) -> InstPlan {
    if i.uid_root { return refused(InstBad::Root); }
    if !i.prefix_ok { return refused(InstBad::BadPrefix); }
    if !i.bin_dir_ok { return refused(InstBad::BadBinDir); }
    if !i.has_info { return refused(InstBad::NoInfo); }
    if !folder_part(&i.build) { return refused(InstBad::BadBuild); }
    if !i.manifest_ok { return refused(InstBad::Manifest); }
    if !i.layout_ok { return refused(InstBad::Layout); }
    let mut folder = String::from(i.release.as_str());
    folder.push('-');
    folder.push_str(&i.build);
    match &i.current {
        Cur::NotLink => return refused(InstBad::CurrentNotLink),
        Cur::NoTarget => return refused(InstBad::CurrentNoTarget),
        Cur::Target(f) => {
            if *f != folder { return refused(InstBad::OtherVersion); }
        }
        Cur::Absent => {}
    }
    let mut rest = String::from("versions/");
    rest.push_str(&folder);
    let target = join_under(&i.prefix, &rest);
    let in_place = match &i.install_dir {
        Some(d) => *d == i.prefix && i.root == target,
        None => false,
    };
    let mut copy_tree = false;
    if !in_place && i.target_on_disk {
        if !i.existing_ok { return refused(InstBad::ExistingManifest); }
        if !i.reused_ok { return refused(InstBad::ExistingLayout); }
    } else if !in_place {
        copy_tree = true;
    }
    let link_current = matches!(i.current, Cur::Absent);
    let wanted = join_under(&i.prefix, "current/bin/lair");
    let mut link_bin = false;
    let mut taken = false;
    match &i.bin {
        Bin::Absent => link_bin = true,
        Bin::NotLink => taken = true,
        Bin::Link(t) => {
            if *t != wanted { taken = true; }
        }
    }
    let action = if copy_tree || link_current || link_bin { Action::Installed } else { Action::Verified };
    InstPlan { bad: if taken { Some(InstBad::BinTaken) } else { None }, copy_tree, link_current, link_bin, action }
}

// ------------------------------------------------------------------ settings.ts
/// A JSON field as the host reads it: `Bool` for a boolean, `Text` for a string, `Int` for a port field whose `Number(value)`
/// is an integer (|n| <= 2^53), `Other` for everything else (missing, null, number, array, object, ...).
pub enum JVal { Other, Bool(bool), Text(String), Int(i64) }

const TAILSCALE_PORT: u32 = 47881;
const CLOUDFLARE_PORT: u32 = 47882;

/// `validPort`: an integer 1024..65535, else the fallback.
pub fn valid_port(v: &JVal, fallback: u32) -> u32 {
    match v {
        JVal::Int(n) => {
            if *n >= 1024 && *n <= 65535 { return *n as u32; }
            fallback
        }
        _ => fallback,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Via { Unset, Cloudflare, Proxy }

/// The fields `normalizeFields` returns (the addresses go through `kept_addresses`; `screen`, `host`, `web` are host).
pub struct Fields {
    pub enabled: bool,
    pub host_name: String,
    pub ts_enabled: bool,
    pub ts_port: u32,
    pub cf_enabled: bool,
    pub cf_port: u32,
    pub via: Via,
    pub push_enabled: bool,
}

pub struct RawIn {
    pub enabled: JVal,
    pub host_name: JVal,
    pub ts_enabled: JVal,
    pub ts_port: JVal,
    pub cf_enabled: JVal,
    pub cf_port: JVal,
    pub cf_via: JVal,
    pub push_enabled: JVal,
}

/// `defaultSettings` without the lists.
pub fn default_fields(host_name: &str) -> Fields {
    Fields {
        enabled: true,
        host_name: String::from(host_name),
        ts_enabled: true,
        ts_port: TAILSCALE_PORT,
        cf_enabled: false,
        cf_port: CLOUDFLARE_PORT,
        via: Via::Unset,
        push_enabled: true,
    }
}

/// `x !== false`.
fn not_false(v: &JVal) -> bool {
    !matches!(v, JVal::Bool(false))
}

fn is_true(v: &JVal) -> bool {
    match v {
        JVal::Bool(b) => *b,
        _ => false,
    }
}

fn name_of(v: &JVal, host_name: &str) -> String {
    match v {
        JVal::Text(t) => {
            let tr = trimmed(t);
            if tr.is_empty() { return String::from(host_name); }
            String::from(tr)
        }
        _ => String::from(host_name),
    }
}

fn via_of(v: &JVal) -> Via {
    match v {
        JVal::Text(t) => {
            if t == "cloudflare" { return Via::Cloudflare; }
            if t == "proxy" { return Via::Proxy; }
            Via::Unset
        }
        _ => Via::Unset,
    }
}

/// `normalizeFields`: the host passes the JSON fields as `JVal`s (with the same optional chaining as Lair) and the default name.
pub fn normalize_fields(raw: &RawIn, host_name: &str) -> Fields {
    Fields {
        enabled: not_false(&raw.enabled),
        host_name: name_of(&raw.host_name, host_name),
        ts_enabled: not_false(&raw.ts_enabled),
        ts_port: valid_port(&raw.ts_port, TAILSCALE_PORT),
        cf_enabled: is_true(&raw.cf_enabled),
        cf_port: valid_port(&raw.cf_port, CLOUDFLARE_PORT),
        via: via_of(&raw.cf_via),
        push_enabled: not_false(&raw.push_enabled),
    }
}

pub struct JRow { pub v: JVal }
pub struct Kept { pub rows: Vec<usize> }

fn row_is_text(row: &JRow) -> bool {
    match &row.v {
        JVal::Text(_) => true,
        _ => false,
    }
}

/// `Array.isArray(raw.addresses) ? raw.addresses.filter(item => typeof item === 'string') : []`: the kept row indices.
pub fn kept_addresses(addresses_arr: bool, rows: &[JRow]) -> Kept {
    let mut kept: Vec<usize> = Vec::new();
    if !addresses_arr { return Kept { rows: kept }; }
    let mut i: usize = 0;
    while i < rows.len() {
        if row_is_text(&rows[i]) { kept.push(i); }
        i += 1;
    }
    Kept { rows: kept }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HostBad { BadFormat, Mismatch }

/// `HOST_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i`.
fn host_id_shape(t: &str) -> bool {
    let b = t.as_bytes();
    if b.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        let dash = i == 8 || i == 13 || i == 18 || i == 23;
        if dash {
            if b[i] != b'-' { return false; }
        } else if !b[i].is_ascii_hexdigit() {
            return false;
        }
        i += 1;
    }
    true
}

/// The host id verdicts of `parseSettingsFile`: a malformed `hostId`, then a file `hostId` (a string) that differs from it
/// after lower-casing. Lower-casing a non-hex text cannot give a hex text, so ASCII case folding decides.
pub fn host_id_check(host_id: &str, file_host_id: &Option<String>) -> Option<HostBad> {
    if !host_id_shape(host_id) { return Some(HostBad::BadFormat); }
    match file_host_id {
        Some(f) => {
            if f.len() != host_id.len() { return Some(HostBad::Mismatch); }
            let a = f.as_bytes();
            let b = host_id.as_bytes();
            let mut i: usize = 0;
            while i < a.len() {
                if a[i].to_ascii_lowercase() != b[i].to_ascii_lowercase() { return Some(HostBad::Mismatch); }
                i += 1;
            }
            None
        }
        None => None,
    }
}

/// `defaultHostName`: the host name without a final `.local`, or `Lair server` when nothing is left.
pub fn default_host_name(host: &str) -> String {
    let cut = if host.ends_with(".local") { &host[..host.len() - 6] } else { host };
    if cut.is_empty() { return String::from("Lair server"); }
    String::from(cut)
}
