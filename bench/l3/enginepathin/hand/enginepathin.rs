// LMAP-MK hand Rust: Lair b7af0679 src/backend/engine-path-probe.ts (see root.pruv). parseSemver / compareVersions are
// copied unchanged from bench/l3/enginever/hand/enginever.rs. root.pruv has the same fns in the same order.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helpers
// the ASCII part of the JS `trim()` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn is_digit(b: u8) -> bool {
    b >= 48 && b <= 57
}

// [0-9A-Za-z.-]
fn is_ident(b: u8) -> bool {
    is_digit(b) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 46 || b == 45
}

fn trim_start(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_space(t[k]) {
        k += 1;
    }
    k
}

fn trim_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && is_space(t[k - 1]) {
        k -= 1;
    }
    k
}

fn digits_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_digit(t[k]) {
        k += 1;
    }
    k
}

fn ident_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_ident(t[k]) {
        k += 1;
    }
    k
}

// the value of 1 to 15 digits (exact in i64; never f64, LG-26)
fn read_num(t: &[u8], a: usize, b: usize) -> i64 {
    let mut v: i64 = 0;
    let mut k = a;
    while k < b {
        v = v * 10 + (t[k] - 48) as i64;
        k += 1;
    }
    v
}

// ---------------------------------------------------------------- parseSemver (43)
// /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/ over the trimmed text; pre is t[pre_lo..pre_hi]
pub struct Semver {
    ok: bool,
    major: i64,
    minor: i64,
    patch: i64,
    has_pre: bool,
    pre_lo: usize,
    pre_hi: usize,
}

fn no_semver() -> Semver {
    Semver { ok: false, major: 0, minor: 0, patch: 0, has_pre: false, pre_lo: 0, pre_hi: 0 }
}

fn parse_semver(text: &str) -> Semver {
    let t = text.as_bytes();
    let lo = trim_start(t, 0, t.len());
    let hi = trim_end(t, lo, t.len());
    let mut k = lo;
    if k < hi && t[k] == 118 {
        k += 1;
    }
    let e1 = digits_end(t, k, hi);
    if e1 == k || e1 - k > 15 || e1 == hi || t[e1] != 46 {
        return no_semver();
    }
    let major = read_num(t, k, e1);
    let e2 = digits_end(t, e1 + 1, hi);
    if e2 == e1 + 1 || e2 - (e1 + 1) > 15 || e2 == hi || t[e2] != 46 {
        return no_semver();
    }
    let minor = read_num(t, e1 + 1, e2);
    let e3 = digits_end(t, e2 + 1, hi);
    if e3 == e2 + 1 || e3 - (e2 + 1) > 15 {
        return no_semver();
    }
    let patch = read_num(t, e2 + 1, e3);
    k = e3;
    let mut has_pre = false;
    let mut pre_lo = 0;
    let mut pre_hi = 0;
    if k < hi && t[k] == 45 {
        let e = ident_end(t, k + 1, hi);
        if e == k + 1 {
            return no_semver();
        }
        has_pre = true;
        pre_lo = k + 1;
        pre_hi = e;
        k = e;
    }
    if k < hi && t[k] == 43 {
        let e = ident_end(t, k + 1, hi);
        if e == k + 1 {
            return no_semver();
        }
        k = e;
    }
    if k != hi {
        return no_semver();
    }
    Semver { ok: true, major, minor, patch, has_pre, pre_lo, pre_hi }
}

// parseSemver as one entry per field (LMAPAH-G1); the text is a (has, text) pair (LMAPAS-G1), `undefined` reads as ''
pub fn parse_semver_ok(has: bool, text: &str) -> bool {
    has && parse_semver(text).ok
}

pub fn parse_semver_major(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).major
}

pub fn parse_semver_minor(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).minor
}

pub fn parse_semver_patch(has: bool, text: &str) -> i64 {
    if !has { return 0; }
    parse_semver(text).patch
}

pub fn parse_semver_pre_has(has: bool, text: &str) -> bool {
    has && parse_semver(text).has_pre
}

pub fn parse_semver_pre(has: bool, text: &str) -> String {
    if !has {
        return String::new();
    }
    let s = parse_semver(text);
    if !s.has_pre {
        return String::new();
    }
    String::from(&text[s.pre_lo..s.pre_hi])
}

// ---------------------------------------------------------------- compareVersions (49)
// the end of the dot-separated id that starts at a
fn dot_end(t: &[u8], a: usize, hi: usize) -> usize {
    let mut k = a;
    while k < hi && t[k] != 46 {
        k += 1;
    }
    k
}

// /^\d+$/
fn all_digits(t: &[u8], a: usize, b: usize) -> bool {
    a < b && digits_end(t, a, b) == b
}

fn zeros_end(t: &[u8], a: usize, b: usize) -> usize {
    let mut k = a;
    while k < b && t[k] == 48 {
        k += 1;
    }
    k
}

// Number(x) < Number(y) ? -1 : 1 with exact values (KD-3): no leading zeros, the shorter is less, then bytes
fn cmp_num(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> i64 {
    let xs = zeros_end(x, xa, xb);
    let ys = zeros_end(y, ya, yb);
    if xb - xs != yb - ys {
        return if xb - xs < yb - ys { -1 } else { 1 };
    }
    let mut q = 0;
    while xs + q < xb && x[xs + q] == y[ys + q] {
        q += 1;
    }
    if xs + q < xb && x[xs + q] < y[ys + q] { -1 } else { 1 }
}

// x < y ? -1 : 1 (the ids are ASCII, so UTF-16 order is byte order)
fn cmp_text(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> i64 {
    let mut q = 0;
    while xa + q < xb && ya + q < yb && x[xa + q] == y[ya + q] {
        q += 1;
    }
    if xa + q == xb {
        return if ya + q == yb { 1 } else { -1 };
    }
    if ya + q < yb && x[xa + q] < y[ya + q] { -1 } else { 1 }
}

fn same_text(x: &[u8], xa: usize, xb: usize, y: &[u8], ya: usize, yb: usize) -> bool {
    if xb - xa != yb - ya {
        return false;
    }
    let mut q = 0;
    while xa + q < xb && x[xa + q] == y[ya + q] {
        q += 1;
    }
    xa + q == xb
}

// the prerelease ids of both sides walked in step (both present)
fn compare_pre(x: &[u8], xlo: usize, xhi: usize, y: &[u8], ylo: usize, yhi: usize) -> i64 {
    let mut xi = xlo;
    let mut yi = ylo;
    while xi <= xhi && yi <= yhi {
        let xe = dot_end(x, xi, xhi);
        let ye = dot_end(y, yi, yhi);
        if !same_text(x, xi, xe, y, yi, ye) {
            let xn = all_digits(x, xi, xe);
            let yn = all_digits(y, yi, ye);
            if xn && yn {
                return cmp_num(x, xi, xe, y, yi, ye);
            }
            if xn != yn {
                return if xn { -1 } else { 1 };
            }
            return cmp_text(x, xi, xe, y, yi, ye);
        }
        if xe == xhi && ye == yhi {
            return 0;
        }
        if xe == xhi {
            return -1;
        }
        if ye == yhi {
            return 1;
        }
        xi = xe + 1;
        yi = ye + 1;
    }
    0
}

// compareVersions as (has, value): has is false when either side is unreadable (`undefined`)
pub fn compare_versions_has(a_has: bool, a: &str, b_has: bool, b: &str) -> bool {
    parse_semver_ok(a_has, a) && parse_semver_ok(b_has, b)
}

pub fn compare_versions(a_has: bool, a: &str, b_has: bool, b: &str) -> i64 {
    if !a_has || !b_has {
        return 0;
    }
    let l = parse_semver(a);
    let r = parse_semver(b);
    if !l.ok || !r.ok {
        return 0;
    }
    if l.major != r.major {
        return if l.major < r.major { -1 } else { 1 };
    }
    if l.minor != r.minor {
        return if l.minor < r.minor { -1 } else { 1 };
    }
    if l.patch != r.patch {
        return if l.patch < r.patch { -1 } else { 1 };
    }
    if !l.has_pre || !r.has_pre {
        return if l.has_pre == r.has_pre { 0 } else if l.has_pre { -1 } else { 1 };
    }
    compare_pre(a.as_bytes(), l.pre_lo, l.pre_hi, b.as_bytes(), r.pre_lo, r.pre_hi)
}


// ================================================================ LMAP-MK pieces (engine-path-probe.ts)
// ---------------------------------------------------------------- version regex (l181)
// `\w` and `\b` are the ASCII sets in JS without the u flag: [0-9A-Za-z_]; every byte >= 128 is a non-word byte.
fn is_dig(b: u8) -> bool {
    b >= 48 && b <= 57
}

fn is_word(b: u8) -> bool {
    is_dig(b) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95
}

// [\w.-]
fn is_pre_byte(b: u8) -> bool {
    is_word(b) || b == 46 || b == 45
}

fn run_end(bytes: &[u8], i: usize, n: usize) -> usize {
    let mut k: usize = i;
    while k < n && is_dig(bytes[k]) {
        k += 1;
    }
    k
}

fn pre_end(bytes: &[u8], i: usize, n: usize) -> usize {
    let mut k: usize = i;
    while k < n && is_pre_byte(bytes[k]) {
        k += 1;
    }
    k
}

// the end of `\d+\.\d+\.\d+(?:-[\w.-]+)?` matched at p, or 0 when it does not match there (a match is never empty)
fn match_end(bytes: &[u8], p: usize, n: usize) -> usize {
    let a: usize = run_end(bytes, p, n);
    if a == p || a >= n || bytes[a] != 46 {
        return 0;
    }
    let b: usize = run_end(bytes, a + 1, n);
    if b == a + 1 || b >= n || bytes[b] != 46 {
        return 0;
    }
    let c: usize = run_end(bytes, b + 1, n);
    if c == b + 1 {
        return 0;
    }
    if c + 1 < n && bytes[c] == 45 && is_pre_byte(bytes[c + 1]) {
        return pre_end(bytes, c + 1, n);
    }
    c
}

// [found, start, end] of the first match as UTF-8 byte offsets; [0, 0, 0] when there is none
pub fn version_span(text: &str) -> Vec<i64> {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = text.len();
    let mut p: usize = 0;
    let mut s: usize = 0;
    let mut e: usize = 0;
    while p < n && e == 0 {
        if is_dig(bytes[p]) && (p == 0 || !is_word(bytes[p - 1])) {
            let m: usize = match_end(bytes, p, n);
            if m != 0 {
                s = p;
                e = m;
            }
        }
        p += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    if e == 0 {
        out.push(0);
        out.push(0);
        out.push(0);
    } else {
        out.push(1);
        out.push(s as i64);
        out.push(e as i64);
    }
    out
}

// ---------------------------------------------------------------- minimum version (l190)
// compareVersions(version, minimum) with `undefined` as code 2
pub fn version_cmp(version: &str, minimum: &str) -> i64 {
    if !compare_versions_has(true, version, true, minimum) {
        return 2;
    }
    compare_versions(true, version, true, minimum)
}

// `minimum && (compareVersions(version, minimum) ?? -1) < 0`; an empty minimum means none
pub fn version_too_old(version: &str, minimum: &str) -> bool {
    if minimum.len() == 0 {
        return false;
    }
    let code: i64 = version_cmp(version, minimum);
    code == 2 || code < 0
}

// ---------------------------------------------------------------- name mark (l36-41)
// engine codes: 0 none, 1 codex, 2 claude, 3 grok, 4 kiro. The mark is lower case ASCII (the /i flag folds ASCII only).
fn mark_text(engine: i64) -> &'static str {
    if engine == 1 { return "codex"; }
    if engine == 2 { return "claude code"; }
    if engine == 3 { return "grok"; }
    if engine == 4 { return "kiro"; }
    ""
}

fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { return b + 32; }
    b
}

// does t hold the pattern at i (case-insensitive ASCII when ci, the pattern lower case then)
fn word_at(t: &[u8], i: usize, n: usize, pat: &[u8], ci: bool) -> bool {
    let m: usize = pat.len();
    if i + m > n {
        return false;
    }
    let mut j: usize = 0;
    while j < m {
        let x: u8 = t[i + j];
        let y: u8 = pat[j];
        if ci {
            if lower(x) != y { return false; }
        } else {
            if x != y { return false; }
        }
        j += 1;
    }
    true
}

pub fn name_mark_ok(engine: i64, text: &str) -> bool {
    let mark: &str = mark_text(engine);
    if mark.len() == 0 {
        return true;
    }
    let t: &[u8] = text.as_bytes();
    let pat: &[u8] = mark.as_bytes();
    let n: usize = text.len();
    let mut i: usize = 0;
    while i < n {
        if word_at(t, i, n, pat, true) {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- version folder (l47)
fn is_sep(b: u8) -> bool {
    b == 92 || b == 47
}

// `v?\d` at i; the v is lower case only unless ci
fn ver_at(t: &[u8], i: usize, n: usize, ci: bool) -> bool {
    let mut k: usize = i;
    if k < n && (t[k] == 118 || (ci && t[k] == 86)) {
        k += 1;
    }
    k < n && is_dig(t[k])
}

// /[\\/]<word>[\\/]v?\d/ at the separator i
fn kw_folder(t: &[u8], i: usize, n: usize, pat: &[u8], ci: bool) -> bool {
    let m: usize = pat.len();
    if !word_at(t, i + 1, n, pat, ci) {
        return false;
    }
    let k: usize = i + 1 + m;
    k < n && is_sep(t[k]) && ver_at(t, k + 1, n, ci)
}

// /[\\/]Cellar[\\/][^\\/]+[\\/]v?\d/ at the separator i
fn cellar_folder(t: &[u8], i: usize, n: usize, pat: &[u8]) -> bool {
    let m: usize = pat.len();
    if !word_at(t, i + 1, n, pat, false) {
        return false;
    }
    let a: usize = i + 1 + m;
    if a >= n || !is_sep(t[a]) {
        return false;
    }
    let mut k: usize = a + 1;
    while k < n && !is_sep(t[k]) {
        k += 1;
    }
    k > a + 1 && k < n && ver_at(t, k + 1, n, false)
}

pub fn folder_warn(chosen: &str) -> bool {
    let t: &[u8] = chosen.as_bytes();
    let n: usize = chosen.len();
    let versions: &str = "versions";
    let releases: &str = "releases";
    let cellar: &str = "Cellar";
    let vb: &[u8] = versions.as_bytes();
    let rb: &[u8] = releases.as_bytes();
    let cb: &[u8] = cellar.as_bytes();
    let mut i: usize = 0;
    while i < n {
        if is_sep(t[i]) {
            if kw_folder(t, i, n, vb, true) || kw_folder(t, i, n, rb, true) || cellar_folder(t, i, n, cb) {
                return true;
            }
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- the judging part of probeEngineBinary (l189-196)
// 0 ok, 1 ok with the version-folder warning, 2 wrong-program, 3 too-old. exit_ok is `output.code === 0`.
pub fn probe_verdict(exit_ok: bool, engine: i64, output: &str, chosen: &str, minimum: &str) -> i64 {
    if !exit_ok {
        return 2;
    }
    let span: Vec<i64> = version_span(output);
    if span[0] == 0 {
        return 2;
    }
    if !name_mark_ok(engine, output) {
        return 2;
    }
    let s: i64 = span[1];
    let e: i64 = span[2];
    if !(output.is_char_boundary(s as usize) && output.is_char_boundary(e as usize)) {
        return 2;
    }
    let version: &str = &output[(s as usize)..(e as usize)];
    if version_too_old(version, minimum) {
        return 3;
    }
    if folder_warn(chosen) {
        return 1;
    }
    0
}

// ---------------------------------------------------------------- enginePathText (l200-222): the Korean `text` only
pub fn path_text(reason: i64, name: &str, path: &str, version: &str, minimum: &str, env: &str, cause: &str) -> String {
    let mut o: String = String::with_capacity(512);
    if reason == 0 {
        o.push_str("이 경로에 파일이 없어(");
        o.push_str(path);
        o.push_str("). 경로를 확인한 뒤 다시 시도해 줘.");
        return o;
    }
    if reason == 1 {
        o.push_str("이 경로는 폴더이거나 앱 묶음(.app)이야(");
        o.push_str(path);
        o.push_str("). 실행 파일 자체를 골라 줘.");
        return o;
    }
    if reason == 2 {
        o.push_str("이 경로는 끊어진 링크야(");
        o.push_str(path);
        o.push_str("). 링크가 가리키는 파일이 있는지 확인해 줘.");
        return o;
    }
    if reason == 3 {
        o.push_str("이 파일에는 실행 권한이 없어(");
        o.push_str(path);
        o.push_str("). 실행할 수 있는 파일을 골라 줘.");
        return o;
    }
    if reason == 4 {
        o.push_str("Windows 에서는 .exe 파일이 필요해(");
        o.push_str(path);
        o.push_str("). 명령 셈 옆의 npm 패키지에서 실제 실행 파일을 찾지 못했어.");
        return o;
    }
    if reason == 5 {
        o.push_str("이 파일은 ");
        o.push_str(name);
        o.push_str("이 아니거나 버전 출력을 읽지 못했어(");
        o.push_str(path);
        o.push_str(").");
        return o;
    }
    if reason == 6 {
        o.push_str("이 ");
        o.push_str(name);
        o.push_str(" 버전(");
        o.push_str(version);
        o.push_str(")이 최소 버전(");
        o.push_str(minimum);
        o.push_str(")보다 낮아. 업데이트한 파일을 골라 줘.");
        return o;
    }
    if reason == 7 {
        o.push_str(name);
        o.push_str("을 설치하거나 업데이트하는 중이라 지금은 실행 파일을 바꿀 수 없어. 끝난 뒤 다시 시도해 줘.");
        return o;
    }
    if reason == 8 {
        o.push_str("환경 변수 ");
        o.push_str(env);
        o.push_str("로 지정돼 있어 여기서 바꿀 수 없어.");
        return o;
    }
    if reason == 9 {
        o.push_str("전체 경로를 넣어 줘(");
        o.push_str(path);
        o.push_str("). 예: /usr/local/bin/claude 또는 D:\\tools\\claude.exe");
        return o;
    }
    if reason == 10 {
        o.push_str("설정 파일을 쓰지 못해 저장하지 않았어. ");
        o.push_str(cause);
        return o;
    }
    if reason == 11 {
        o.push_str("이 경로는 버전 폴더 안이라 업데이트 뒤에 끊길 수 있어. 가능하면 업데이트해도 바뀌지 않는 경로(예: 링크)를 골라 줘.");
        return o;
    }
    o
}
