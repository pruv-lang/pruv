// LMAP-NM hand Rust: Claude compaction failure reason, summary cut, message text, minimal summary argv.
// Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1). Lair d0be5789.

const SUMMARY_LIMIT: usize = 60000;
const REASON_LIMIT: usize = 2000;
const MAX_SAFE: i64 = 9007199254740991;
const MINIMAL_SYSTEM: &str = "You summarize the single text given in the user message. Use no tools. Reply only with the requested summary.";

// Byte index after at most `limit` UTF-16 units; an astral code point that does not fit is dropped (KD-2).
fn cut_at(text: &str, limit: usize) -> usize {
    let bytes = text.as_bytes();
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c >= 240 {
            if n + 2 > limit { break; }
            n += 2;
        } else if c < 128 || c >= 192 {
            if n + 1 > limit { break; }
            n += 1;
        }
        i += 1;
    }
    i
}

// failureError: 0 no reason, 1 not enough messages, 2 error prefix.
pub fn compact_failure(raw: &str) -> i64 {
    if raw.is_empty() { return 0; }
    let bytes = raw.as_bytes();
    let needle = "Not enough messages".as_bytes();
    let mut i: usize = 0;
    while i + needle.len() <= bytes.len() {
        let mut k: usize = 0;
        while k < needle.len() && bytes[i + k] == needle[k] { k += 1; }
        if k == needle.len() { return 1; }
        i += 1;
    }
    2
}

// raw.slice(0, 2000)
pub fn compact_reason(raw: &str) -> String {
    let end = cut_at(raw, REASON_LIMIT);
    let mut out = String::with_capacity(end);
    if raw.is_char_boundary(end) { out.push_str(&raw[..end]); }
    out
}

// bytes kept of the trimmed summary: value.length > 60000 is a cut (keep < len), otherwise everything.
pub fn summary_keep(value: &str) -> i64 {
    cut_at(value, SUMMARY_LIMIT) as i64
}

// messageText: kind 0 string content, 2 array of blocks, other empty. lens[i] < 0 skips a block; joined holds the kept texts.
pub fn message_text(kind: i64, text: &str, joined: &str, lens: &[i64]) -> String {
    if kind == 0 { return text.to_string(); }
    if kind != 2 { return String::new(); }
    let mut out = String::with_capacity(joined.len() + 2 * lens.len());
    let mut off: usize = 0;
    let mut first = true;
    for &l in lens {
        if l < 0 { continue; }
        let l = l as usize;
        if l > joined.len() - off { break; }
        if !(joined.is_char_boundary(off) && joined.is_char_boundary(off + l)) { break; }
        if !first { out.push_str("\n\n"); }
        out.push_str(&joined[off..off + l]);
        off += l;
        first = false;
    }
    out
}

// count (compact): kind 1 holds an exact integer `value`; other kinds are not a safe integer.
pub fn count_opt(kind: i64, value: i64) -> i64 {
    if kind == 1 && value >= 0 && value <= MAX_SAFE { value } else { -1 }
}

// count (summary)
pub fn count_or_zero(kind: i64, value: i64) -> i64 {
    if kind == 1 && value >= 0 && value <= MAX_SAFE { value } else { 0 }
}

// minimalArgs: the argv joined by NUL (the host splits on NUL, so the empty `--tools` value survives).
pub fn minimal_args(model: &str, thread: &str, settings_json: &str) -> String {
    let mut s = String::with_capacity(settings_json.len() + model.len() + thread.len() + 480);
    s.push_str("-p\0--output-format\0stream-json\0--input-format\0stream-json\0--verbose\0--permission-prompt-tool\0stdio\0--permission-mode\0manual\0--tools\0\0--settings\0");
    s.push_str(settings_json);
    s.push_str("\0--strict-mcp-config\0--append-system-prompt\0");
    s.push_str(MINIMAL_SYSTEM);
    s.push_str("\0--system-prompt-snapshot\0off");
    if model != "default" {
        s.push_str("\0--model\0");
        s.push_str(model);
    }
    s.push_str("\0--disable-slash-commands");
    if !thread.is_empty() {
        s.push_str("\0--resume\0");
        s.push_str(thread);
        s.push_str("\0--fork-session");
    }
    s.push_str("\0--no-session-persistence");
    s
}
