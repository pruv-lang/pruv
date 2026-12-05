// LMAP-FB hand Rust: the decision half of Lair 67a8cfa4 src/backend/browser-cowork.ts (pushBrowserStep, siteRisks,
// cleanFiles, clip / ratio / size, cleanFill, handoffReasonLabel, currentSiteRisks, actionScope, the risk cleaning of
// approveAction and its grant check) with the tables of src/shared/browser-origins.ts / schedule-lists.ts and the step
// limits of src/backend/browser-tools.ts:26-27. Written first; root.pruv has the same functions in the same order.
// Codes: risk payment 0 delete 1 send 2 account 3 submit 4 unknown 5 credential 6 upload 7; mode ask 0 site 1 allow 2;
// op click 0 press 1 type 2 dialog 3 fill-login 4 fill-code 5 fill-profile 6 upload 7; part login 0 code 1 profile 2;
// section shipping 0 billing 1 named 2 none 3; profile kinds in BROWSER_PROFILE_KINDS order 0..11; -1 = not in table.
#![allow(dead_code)]

// ---------------------------------------------------------------- constants (browser-tools.ts, browser-origins.ts)
pub fn step_limit() -> i64 { 200 }
pub fn step_image_limit() -> i64 { 60 }
pub fn fill_fields() -> i64 { 30 }
pub fn fill_profiles() -> i64 { 20 }
pub fn profile_kinds() -> i64 { 12 }
pub fn sections() -> i64 { 4 }
pub fn risk_kinds() -> i64 { 8 }
pub fn approval_ops() -> i64 { 8 }
pub fn unknown_risk() -> i64 { 5 }
pub fn op_fill_profile() -> i64 { 6 }
pub fn op_upload() -> i64 { 7 }
pub fn mode_site() -> i64 { 1 }
pub fn mode_allow() -> i64 { 2 }

// ---------------------------------------------------------------- pushBrowserStep (40)
// [n, dropped, image]: n 0 when the step is dropped (record full); image 0 none / 1 kept / 2 dropped to 'limit'.
pub fn step_push(dropped: i64, images: &[bool], has_image: bool) -> Vec<i64> {
    let count = images.len() as i64;
    let mut out = Vec::new();
    if count >= step_limit() {
        out.push(0);
        out.push(dropped + 1);
        out.push(0);
        return out;
    }
    let mut image = 0;
    if has_image {
        let mut held: i64 = 0;
        let mut i = 0;
        while i < images.len() {
            if images[i] {
                held += 1;
            }
            i += 1;
        }
        image = if held >= step_image_limit() { 2 } else { 1 };
    }
    out.push(count + dropped + 1);
    out.push(dropped);
    out.push(image);
    out
}

// ---------------------------------------------------------------- siteRisks (95), currentSiteRisks (214), actionScope (223)
// BROWSER_ALWAYS_ASK_RISKS is empty at 67a8cfa4 (payment follows the setting).
fn always_ask(_kind: i64) -> bool { false }

// modes[risk] is 'allow' or 'site' (a code outside the table has no mode).
fn passes(kind: i64, modes: &[i64]) -> bool {
    if kind < 0 || kind >= risk_kinds() {
        return false;
    }
    let m = modes[kind as usize];
    m == mode_allow() || m == mode_site()
}

fn is_site(kind: i64, modes: &[i64]) -> bool {
    kind >= 0 && kind < risk_kinds() && modes[kind as usize] == mode_site()
}

pub fn site_risks(risks: &[i64], modes: &[i64]) -> Vec<i64> {
    let n = risks.len();
    let mut i = 0;
    while i < n {
        let r = risks[i];
        if always_ask(r) || !passes(r, modes) {
            return Vec::new();
        }
        i += 1;
    }
    let mut out = Vec::new();
    let mut j = 0;
    while j < n {
        let r = risks[j];
        if is_site(r, modes) {
            out.push(r);
        }
        j += 1;
    }
    out
}

fn site_count(modes_ok: bool, risks: &[i64], modes: &[i64]) -> i64 {
    if !modes_ok {
        return 0;
    }
    site_risks(risks, modes).len() as i64
}

// approveAction `remember`: currentSiteRisks(projectPath, risks).length > 0
pub fn remember_flag(modes_ok: bool, risks: &[i64], modes: &[i64]) -> bool {
    site_count(modes_ok, risks, modes) > 0
}

// actionScope: 1 project, 0 once.
pub fn action_scope(project: bool, remember: bool, has_cwd: bool, modes_ok: bool, risks: &[i64], modes: &[i64]) -> i64 {
    if !project || !remember || !has_cwd {
        return 0;
    }
    if site_count(modes_ok, risks, modes) > 0 { 1 } else { 0 }
}

// ---------------------------------------------------------------- UTF-16 cuts (slice(0, max))
// UTF-16 units of the char a byte starts: 2 for a 4-byte lead, 0 for a continuation byte, else 1.
fn unit_size(c: u8) -> i64 {
    if c >= 240 {
        2
    } else if c >= 128 && c < 192 {
        0
    } else {
        1
    }
}

// The end byte of the longest prefix of t[from..] with at most max UTF-16 units (a pair across the cut is dropped, KD-1).
fn cut_end(t: &[u8], from: usize, max: i64) -> usize {
    let n = t.len();
    let mut units: i64 = 0;
    let mut k = from;
    while k < n {
        let size = unit_size(t[k]);
        if size != 0 {
            if units + size > max {
                return k;
            }
            units += size;
        }
        k += 1;
    }
    n
}

// clip: value.slice(0, max) (the host maps a non-string or empty value to undefined).
pub fn clip_text(value: &str, max: i64) -> String {
    let end = cut_end(value.as_bytes(), 0, max);
    value[..end].to_string()
}

// approveAction clip sizes (251-262): origin 0, target role 1, target name 2, destination 3, text 4, dialog 5; a file
// name (cleanFiles) is 6.
pub fn clip_max(field: i64) -> i64 {
    if field == 0 {
        300
    } else if field == 1 {
        200
    } else if field == 2 {
        500
    } else if field == 3 {
        4096
    } else if field == 4 {
        500
    } else if field == 5 {
        1000
    } else {
        200
    }
}

pub fn clip_field(field: i64, value: &str) -> String {
    clip_text(value, clip_max(field))
}

// ---------------------------------------------------------------- cleanFiles (101), size (116), ratio (115)
// The start byte of the last segment after '/' or '\'.
fn tail_start(path: &[u8]) -> usize {
    let mut k = path.len();
    while k > 0 {
        let c = path[k - 1];
        if c == b'/' || c == b'\\' {
            return k;
        }
        k -= 1;
    }
    0
}

// name.split(/[\\/]/).pop().slice(0, 200)
pub fn file_name(path: &str) -> String {
    let b = path.as_bytes();
    let from = tail_start(b);
    let end = cut_end(b, from, clip_max(6));
    path[from..end].to_string()
}

// The kept file rows: at most 5, the last segment non-empty (a non-string name comes as "").
pub fn files_keep(names: &[String]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < names.len() {
        if out.len() >= 5 {
            break;
        }
        let b = names[i].as_bytes();
        if tail_start(b) < b.len() {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// Math.max(0, Math.round(size)) for a finite number (kind 1), else 0. KD-2: sizes are integers.
pub fn file_bytes(kind: i64, value: i64) -> i64 {
    if kind != 1 {
        return 0;
    }
    if value < 0 { 0 } else { value }
}

// size(): Math.max(0, Math.min(100000, Math.round(v))) for a finite number, else 0.
pub fn image_size(kind: i64, value: i64) -> i64 {
    if kind != 1 {
        return 0;
    }
    if value < 0 {
        0
    } else if value > 100000 {
        100000
    } else {
        value
    }
}

// rect: the four ratios are finite numbers.
pub fn rect_kept(fx: bool, fy: bool, fw: bool, fh: bool) -> bool {
    fx && fy && fw && fh
}

// ---------------------------------------------------------------- cleanFill (118)
// [] = undefined, else [part, count, section (-1 none), index (-1 none), kinds...].
pub fn fill_codes(part: i64, kinds_ok: bool, kinds: &[i64], count_kind: i64, count: i64, section: i64, index_kind: i64, index: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if part < 0 || part > 2 || !kinds_ok {
        return out;
    }
    out.push(part);
    let mut c = 0;
    if count_kind == 1 {
        c = if count < 0 { 0 } else if count > fill_fields() { fill_fields() } else { count };
    }
    out.push(c);
    out.push(if section >= 0 && section < sections() { section } else { -1 });
    out.push(if index_kind == 1 && index >= 1 && index <= fill_profiles() { index } else { -1 });
    let mut seen = [false; 12];
    let mut i = 0;
    while i < kinds.len() {
        let k = kinds[i];
        if k >= 0 && k < profile_kinds() && !seen[k as usize] {
            seen[k as usize] = true;
            out.push(k);
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- approveAction (237, 251-262)
// grantable(action) and the token: a string, not empty, at most 200 UTF-16 units (a non-string token comes as "").
pub fn can_grant(op: i64, token: &str) -> bool {
    if op < 0 || op >= approval_ops() {
        return false;
    }
    let b = token.as_bytes();
    b.len() > 0 && cut_end(b, 0, 200) == b.len()
}

// [...new Set(risk.risks.filter(in table))], or [unknown] when none is left.
pub fn risks_clean(risks: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut seen = [false; 8];
    let mut i = 0;
    while i < risks.len() {
        let r = risks[i];
        if r >= 0 && r < risk_kinds() && !seen[r as usize] {
            seen[r as usize] = true;
            out.push(r);
        }
        i += 1;
    }
    if out.is_empty() {
        out.push(unknown_risk());
    }
    out
}

// risk.target && risk.op !== 'fill-profile'
pub fn target_kept(has_target: bool, op: i64) -> bool {
    has_target && op != op_fill_profile()
}

// risk.op === 'upload'
pub fn files_for(op: i64) -> bool {
    op == op_upload()
}

// ---------------------------------------------------------------- handoffReasonLabel (150)
fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

// reason.split('\n')[0].replace(/\d{4,}/g, '••••').slice(0, 80)
pub fn reason_label(reason: &str) -> String {
    let b = reason.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(if n < 240 { n } else { 240 });
    let mut units: i64 = 0;
    let mut k = 0;
    while k < n && b[k] != b'\n' {
        if is_digit(b[k]) {
            let mut e = k;
            while e < n && is_digit(b[e]) {
                e += 1;
            }
            if e - k >= 4 {
                let mut d = 0;
                while d < 4 {
                    if units + 1 > 80 {
                        return out;
                    }
                    out.push('\u{2022}');
                    units += 1;
                    d += 1;
                }
            } else {
                while k < e {
                    if units + 1 > 80 {
                        return out;
                    }
                    out.push(b[k] as char);
                    units += 1;
                    k += 1;
                }
            }
            k = e;
        } else {
            let start = k;
            let size = unit_size(b[k]);
            k += 1;
            while k < n && unit_size(b[k]) == 0 {
                k += 1;
            }
            if units + size > 80 {
                return out;
            }
            out.push_str(&reason[start..k]);
            units += size;
        }
    }
    out
}
