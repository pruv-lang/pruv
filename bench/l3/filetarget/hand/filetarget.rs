fn is_upper(b: u8) -> bool {
    b >= 65 && b <= 90
}

// out + t[lo..hi] with ASCII upper case lowered (KD-2)
fn push_lower(mut out: String, t: &str, lo: usize, hi: usize) -> String {
    let b = t.as_bytes();
    let mut a = lo;
    let mut k = lo;
    while k < hi {
        if is_upper(b[k]) {
            out.push_str(&t[a..k]);
            out.push((b[k] + 32) as char);
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&t[a..hi]);
    out
}

// split('.').pop(): the start of the text after the last '.', 0 when there is none
fn ext_start(name: &str) -> usize {
    let b = name.as_bytes();
    let mut k = b.len();
    while k > 0 && b[k - 1] != 46 {
        k -= 1;
    }
    k
}

// fileExt (l15)
pub fn file_ext(name: &str) -> String {
    let lo = ext_start(name);
    push_lower(String::with_capacity(name.len() - lo), name, lo, name.len())
}

// name[lo..].toLowerCase() === entry for a lower-case ASCII entry
fn ext_is(name: &str, lo: usize, entry: &str) -> bool {
    let b = name.as_bytes();
    let e = entry.as_bytes();
    if b.len() - lo != e.len() {
        return false;
    }
    let mut k = 0;
    while k < e.len() {
        let mut c = b[lo + k];
        if is_upper(c) {
            c += 32;
        }
        if c != e[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn listed<const N: usize>(table: [&str; N], name: &str, lo: usize) -> bool {
    let mut i = 0;
    while i < table.len() {
        if ext_is(name, lo, table[i]) {
            return true;
        }
        i += 1;
    }
    false
}

// fileKind (l19) over KIND_BY_EXT (l2), one table per kind in the TS order
pub fn file_kind(name: &str) -> String {
    let image: [&str; 13] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "heic", "avif", "tiff", "tif", "jfif"];
    let video: [&str; 7] = ["mp4", "mov", "webm", "mkv", "avi", "m4v", "ogv"];
    let audio: [&str; 9] = ["mp3", "wav", "m4a", "ogg", "flac", "aac", "opus", "oga", "weba"];
    let doc: [&str; 12] = ["md", "txt", "pdf", "docx", "doc", "csv", "xlsx", "xls", "rtf", "odt", "ppt", "pptx"];
    let code: [&str; 30] = [
        "js", "ts", "jsx", "tsx", "py", "go", "rs", "rb", "java", "c", "cpp", "h", "hpp", "sh", "zsh", "bash", "json",
        "yaml", "yml", "toml", "html", "css", "scss", "sql", "xml", "php", "swift", "kt", "dart", "lua",
    ];
    let lo = ext_start(name);
    if listed(image, name, lo) {
        return String::from("image");
    }
    if listed(video, name, lo) {
        return String::from("video");
    }
    if listed(audio, name, lo) {
        return String::from("audio");
    }
    if listed(doc, name, lo) {
        return String::from("doc");
    }
    if listed(code, name, lo) {
        return String::from("code");
    }
    String::from("other")
}

pub fn has_files(attach_counts: &[i64], result_counts: &[i64]) -> bool {
    let mut i = 0;
    while i < attach_counts.len() {
        if attach_counts[i] > 0 || result_counts[i] > 0 {
            return true;
        }
        i += 1;
    }
    false
}

pub fn item_key(has_key: bool, key: &str, session_id: &str, turn_id: &str, kind: &str,
                attachment_id: &str, path: &str) -> String {
    if has_key {
        return String::from(key);
    }
    let size = session_id.len() + turn_id.len() + kind.len() + attachment_id.len() + path.len() + 4;
    let mut s = String::with_capacity(size);
    s.push_str(session_id);
    s.push_str("\n");
    s.push_str(turn_id);
    s.push_str("\n");
    s.push_str(kind);
    s.push_str("\n");
    s.push_str(attachment_id);
    s.push_str("\n");
    s.push_str(path);
    s
}

pub fn broken_code(has_note: bool, denied: bool) -> i64 {
    if has_note { return 0; }
    if denied { return 1; }
    2
}

pub fn origin_codes(via: i64, is_attachment: bool, is_reference: bool, is_changed: bool, change: i64) -> i64 {
    if via == 4 { return 0; }
    if via == 1 { return 1; }
    if via == 2 { return 2; }
    if via == 3 { return 3; }
    if is_attachment {
        if is_reference { return 4; }
        return 5;
    }
    if is_changed { return 6 + 16 * change; }
    7 + 16 * change
}

pub fn steer_jump_applies(unused: bool, via: i64, has_steer_id: bool, has_turn_id: bool) -> bool {
    !unused && via == 1 && has_steer_id && has_turn_id
}

pub fn context_code(unused: bool, loose: bool, is_result: bool) -> i64 {
    if unused {
        if loose { return 0; }
        return 1;
    }
    if is_result { return 2; }
    3
}

pub fn show_follow_up(unused: bool, is_result: bool, is_reference: bool) -> bool {
    !unused && (is_result || is_reference)
}

pub fn target_code(via: i64, is_result: bool, has_turn_id: bool, loose: bool) -> i64 {
    if via == 4 && has_turn_id { return 0; }
    if is_result && has_turn_id { return 1; }
    if loose { return 2; }
    if (via == 2 || via == 3) && !has_turn_id { return 3; }
    4
}

pub fn wants_thumb(available: bool, loose: bool, name: &str) -> bool {
    if !available || loose { return false; }
    let kind = file_kind(name);
    if kind == "image" || kind == "video" || kind == "audio" { return true; }
    let ext = file_ext(name);
    ext == "pdf"
}
