// LMAP-FE hand Rust: Lair src/backend/code-completion.ts (efbc399e) decision half, written first.
// Codes: format 0 suffix, 1 qwen, 2 codellama, 3 deepseek, 4 starcoder (FORMATS l42), -1 other; engine in EngineId type
// order (0 codex, 1 claude, 2 grok, ...); ProviderKind 0 api-key, 1 custom, 2 local; failure kind 0 connect, 1 status,
// 2 timeout, 3 shape, 4 large, 5 redirect. Texts are UTF-8 `&str`.
#![allow(dead_code)]

/// MAX_LINES (l14).
pub fn max_lines() -> i64 { 12 }

/// MAX_TOKENS (l15).
pub fn max_tokens() -> i64 { 128 }

/// hostOf (l22): the host parses the URL (LMAPBE-G1); a parse failure is "".
pub fn host_of(parsed: bool, host: &str) -> String {
    if !parsed {
        return String::new();
    }
    host.to_string()
}

/// accountCompletionUrl (l25): Err 1 api-key account, 2 no address, 3 Anthropic-shaped address.
pub fn account_completion_url(engine: i64, kind: i64, base_url: &str, api_messages: bool) -> Result<String, i64> {
    if kind == 0 {
        return Err(1);
    }
    if base_url.is_empty() {
        return Err(2);
    }
    if kind == 2 {
        let mut out = String::with_capacity(base_url.len() + 15);
        out.push_str(base_url);
        out.push_str("/v1/completions");
        return Ok(out);
    }
    if engine == 1 || (engine == 2 && api_messages) {
        return Err(3);
    }
    let mut out = String::with_capacity(base_url.len() + 12);
    out.push_str(base_url);
    out.push_str("/completions");
    Ok(out)
}

/// directApiBase (l34) after the host's normalizeProviderUrl answered `url`: `/\/v1$/` keeps it, else + "/v1".
pub fn direct_api_base(url: &str) -> String {
    let b = url.as_bytes();
    let n = b.len();
    if n >= 3 && b[n - 3] == 47 && b[n - 2] == 118 && b[n - 1] == 49 {
        return url.to_string();
    }
    let mut out = String::with_capacity(n + 3);
    out.push_str(url);
    out.push_str("/v1");
    out
}

/// FORMATS.includes (l42) on the host's code.
fn valid_format(format: i64) -> bool { format >= 0 && format <= 4 }

fn model_byte(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
        || c == 46 || c == 95 || c == 58 || c == 47 || c == 91 || c == 93 || c == 45
}

/// PROVIDER_MODEL_NAME (provider-accounts.ts:12) `/^[a-z\d][a-z\d._:/[\]-]{0,127}$/i`, exact on bytes.
fn model_name_ok(model: &str) -> bool {
    let b = model.as_bytes();
    let n = b.len();
    if n < 1 || n > 128 {
        return false;
    }
    let c = b[0];
    if !((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)) {
        return false;
    }
    let mut k = 1;
    while k < n {
        if !model_byte(b[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// Copied unchanged from bench/l3/acctname/hand/acctname.rs (LMAP-CW): is_hex_lower, valid_account_id.
fn is_hex_lower(c: u8) -> bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 102) }

/// `/^acc_[a-f\d]{16}$/.test(value)`.
pub fn valid_account_id(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 20 {
        return false;
    }
    if b[0] != 97 || b[1] != 99 || b[2] != 99 || b[3] != 95 {
        return false;
    }
    let mut k = 4;
    while k < 20 {
        if !is_hex_lower(b[k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// readCodeCompletionSetting (l45) over the host's reads of `raw`: 0 undefined, 1 account setting, 2 address setting.
/// source_kind 0 'account', 1 'address', -1 other; address_ok = normalizeProviderUrl(source.baseUrl) has no error.
pub fn setting_kind(raw_obj: bool, enabled_bool: bool, format: i64, source_obj: bool, model_str: bool, model: &str,
                    source_kind: i64, account_str: bool, account_id: &str, address_ok: bool) -> i64 {
    if !raw_obj {
        return 0;
    }
    if !enabled_bool || !valid_format(format) {
        return 0;
    }
    if !source_obj || !model_str || !model_name_ok(model) {
        return 0;
    }
    if source_kind == 0 {
        if !account_str || !valid_account_id(account_id) {
            return 0;
        }
        return 1;
    }
    if source_kind == 1 {
        if !address_ok {
            return 0;
        }
        return 2;
    }
    0
}

/// MARKERS[format].stop (l66): count and entries (format 1..4).
fn stop_count(format: i64) -> i64 { if format == 0 { 0 } else { 3 } }

fn stop_marker(format: i64, i: i64) -> &'static str {
    if format == 1 {
        if i == 0 { return "<|endoftext|>"; }
        if i == 1 { return "<|file_sep|>"; }
        return "<|fim_pad|>";
    }
    if format == 2 {
        if i == 0 { return "<EOT>"; }
        if i == 1 { return "<PRE>"; }
        return "<SUF>";
    }
    if format == 3 {
        if i == 0 { return "<｜end▁of▁sentence｜>"; }
        if i == 1 { return "<｜fim▁begin｜>"; }
        return "<｜fim▁hole｜>";
    }
    if i == 0 { return "<|endoftext|>"; }
    if i == 1 { return "<file_sep>"; }
    "<fim_prefix>"
}

/// ALL_MARKERS[format] (l74) for 1..4; format 0 is EVERY_MARKER (l80) in Set insertion order.
fn marker_count(format: i64) -> i64 {
    if format == 0 { return 20; }
    if format == 1 { return 7; }
    if format == 4 { return 6; }
    4
}

fn marker(format: i64, i: i64) -> &'static str {
    if format == 1 || (format == 0 && i < 7) {
        if i == 0 { return "<|fim_prefix|>"; }
        if i == 1 { return "<|fim_suffix|>"; }
        if i == 2 { return "<|fim_middle|>"; }
        if i == 3 { return "<|fim_pad|>"; }
        if i == 4 { return "<|endoftext|>"; }
        if i == 5 { return "<|file_sep|>"; }
        return "<|repo_name|>";
    }
    if format == 2 || (format == 0 && i < 11) {
        let j = if format == 0 { i - 7 } else { i };
        if j == 0 { return "<PRE>"; }
        if j == 1 { return "<SUF>"; }
        if j == 2 { return "<MID>"; }
        return "<EOT>";
    }
    if format == 3 || (format == 0 && i < 15) {
        let j = if format == 0 { i - 11 } else { i };
        if j == 0 { return "<｜fim▁begin｜>"; }
        if j == 1 { return "<｜fim▁hole｜>"; }
        if j == 2 { return "<｜fim▁end｜>"; }
        return "<｜end▁of▁sentence｜>";
    }
    if format == 0 {
        // starcoder without the duplicate '<|endoftext|>'
        if i == 15 { return "<fim_prefix>"; }
        if i == 16 { return "<fim_suffix>"; }
        if i == 17 { return "<fim_middle>"; }
        if i == 18 { return "<fim_pad>"; }
        return "<file_sep>";
    }
    if i == 0 { return "<fim_prefix>"; }
    if i == 1 { return "<fim_suffix>"; }
    if i == 2 { return "<fim_middle>"; }
    if i == 3 { return "<fim_pad>"; }
    if i == 4 { return "<|endoftext|>"; }
    "<file_sep>"
}

/// completionBody (l83) `stop`: MARKERS[format].stop + '\n\n\n'; the suffix format sends '\n\n\n' only.
pub fn stop_markers(format: i64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let n = stop_count(format);
    let mut i = 0;
    while i < n {
        out.push(stop_marker(format, i).to_string());
        i += 1;
    }
    out.push("\n\n\n".to_string());
    out
}

/// completionBody (l83) `prompt`: the prefix for the suffix format, else MARKERS[format].build(prefix, suffix).
pub fn completion_prompt(format: i64, prefix: &str, suffix: &str) -> String {
    if format == 0 {
        return prefix.to_string();
    }
    let n = prefix.len() + suffix.len();
    if format == 1 {
        let mut out = String::with_capacity(n + 42);
        out.push_str("<|fim_prefix|>");
        out.push_str(prefix);
        out.push_str("<|fim_suffix|>");
        out.push_str(suffix);
        out.push_str("<|fim_middle|>");
        return out;
    }
    if format == 2 {
        let mut out = String::with_capacity(n + 18);
        out.push_str("<PRE> ");
        out.push_str(prefix);
        out.push_str(" <SUF>");
        out.push_str(suffix);
        out.push_str(" <MID>");
        return out;
    }
    if format == 3 {
        let mut out = String::with_capacity(n + 54);
        out.push_str("<｜fim▁begin｜>");
        out.push_str(prefix);
        out.push_str("<｜fim▁hole｜>");
        out.push_str(suffix);
        out.push_str("<｜fim▁end｜>");
        return out;
    }
    let mut out = String::with_capacity(n + 36);
    out.push_str("<fim_prefix>");
    out.push_str(prefix);
    out.push_str("<fim_suffix>");
    out.push_str(suffix);
    out.push_str("<fim_middle>");
    out
}

/// completionBody (l86) `suffix`: `suffix || '\n'` for the suffix format, absent for the FIM formats.
pub fn completion_suffix(format: i64, suffix: &str) -> Option<String> {
    if format != 0 {
        return None;
    }
    if suffix.is_empty() {
        return Some("\n".to_string());
    }
    Some(suffix.to_string())
}

// Copied unchanged from bench/l3/acctname/hand/acctname.rs (LMAP-CW): space_at, space_before (JS trim / \s set).
/// Byte length of a JS white space / line terminator char starting at `k` within t[k..hi), 0 if none.
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at `hi` within t[lo..hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// `text.slice(0, hi).indexOf(form, from)` over bytes (form not empty); -1 if none.
fn index_of(text: &[u8], form: &[u8], from: usize, hi: usize) -> i64 {
    let first = form[0];
    let m = form.len();
    let mut i = from;
    while i + m <= hi {
        if text[i] == first {
            let mut k = 1;
            while k < m && text[i + k] == form[k] {
                k += 1;
            }
            if k == m {
                return i as i64;
            }
        }
        i += 1;
    }
    -1
}

/// `value.replace(/\n\s*$/, '')` on t[0..cut): the first LF inside the trailing white space run, else cut.
fn trim_end(t: &[u8], cut: usize) -> usize {
    let mut j = cut;
    while j > 0 {
        let s = space_before(t, 0, j);
        if s == 0 {
            break;
        }
        j -= s;
    }
    while j < cut {
        if t[j] == 10 {
            return j;
        }
        j += 1;
    }
    cut
}

/// cleanCompletion (l91).
pub fn clean_completion(text: &str, format: i64, suffix: &str) -> String {
    // raw.replace(/\r\n?/g, '\n'): copy the runs between CRs.
    let raw = text.as_bytes();
    let n = raw.len();
    let mut t = String::with_capacity(n);
    let mut a = 0;
    let mut k = 0;
    while k < n {
        if raw[k] == 13 {
            t.push_str(&text[a..k]);
            t.push('\n');
            if k + 1 < n && raw[k + 1] == 10 {
                k += 1;
            }
            a = k + 1;
        }
        k += 1;
    }
    t.push_str(&text[a..n]);
    // the earliest marker of the format (EVERY_MARKER for the suffix format)
    let b = t.as_bytes();
    let mut cut = b.len();
    let count = marker_count(format);
    let mut i = 0;
    while i < count {
        let mk = marker(format, i).as_bytes();
        let at = index_of(b, mk, 0, if cut + mk.len() - 1 < b.len() { cut + mk.len() - 1 } else { b.len() });
        if at >= 0 {
            cut = at as usize;
        }
        i += 1;
    }
    // the first suffix line with text after trimStart (lines end at LF, CR or CRLF)
    let sb = suffix.as_bytes();
    let sn = sb.len();
    let mut lo = 0;
    let mut hi = 0;
    let mut a = 0;
    while a < sn {
        let mut e = a;
        while e < sn && sb[e] != 10 && sb[e] != 13 {
            e += 1;
        }
        let mut s = a;
        while s < e {
            let w = space_at(sb, s, e);
            if w == 0 {
                break;
            }
            s += w;
        }
        if s < e {
            lo = s;
            hi = e;
            break;
        }
        if e + 1 < sn && sb[e] == 13 && sb[e + 1] == 10 {
            e += 1;
        }
        a = e + 1;
    }
    // cut where that line appears followed by the end or a LF
    if lo < hi {
        let first = &suffix.as_bytes()[lo..hi];
        let mut from = 0;
        while from < cut {
            let at = index_of(b, first, from, cut);
            if at < 0 {
                break;
            }
            let after = at as usize + first.len();
            if after == cut || b[after] == 10 {
                cut = at as usize;
                break;
            }
            from = at as usize + 1;
        }
    }
    cut = trim_end(b, cut);
    // at most 12 lines: cut at the 12th LF, then trim again
    let mut lines = 0;
    let mut p = 0;
    while p < cut {
        if b[p] == 10 {
            lines += 1;
            if lines == max_lines() {
                cut = trim_end(b, p);
                break;
            }
        }
        p += 1;
    }
    t.truncate(cut);
    t
}

/// failureText (l115) as a message code: 0 connect, 1 status 404, 2 status, 3 timeout, 4 shape, 5 large, 6 redirect.
/// `status` is -1 when the failure has none.
pub fn failure_code(kind: i64, status: i64) -> i64 {
    if kind == 1 {
        if status == 404 {
            return 1;
        }
        return 2;
    }
    if kind == 2 {
        return 3;
    }
    if kind == 3 {
        return 4;
    }
    if kind == 4 {
        return 5;
    }
    if kind == 5 {
        return 6;
    }
    0
}
