// Hand Rust for the pure judgement parts of Lair src/desktop/browser/risk-gate.ts (54e1878a).
// Byte walks use u8 / usize. Page reads, the token map and the card stay on the host.

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

// op codes: 0 other, 1 click, 2 press, 3 type, 4 dialog.
// riskGate early ladder (l139-152): 0 run (not a gated op), 1 pass -> run, 2 pass -> stale, 3 continue to the frame / url reads.
pub fn gate_early(op: i64, has_grant: bool, submit: bool, accept: bool, has_dialog: bool, press_gated: bool) -> i64 {
    if op < 1 || op > 4 {
        return 0;
    }
    let passes = (op == 3 && !submit) || (op == 4 && (!accept || !has_dialog)) || (op == 2 && !press_gated);
    gate_pass(has_grant, passes)
}

// A `pass()` point (l143-147): 3 continue, 2 stale (grant dropped), 1 run.
pub fn gate_pass(has_grant: bool, passes: bool) -> i64 {
    if !passes {
        return 3;
    }
    if has_grant {
        return 2;
    }
    1
}

// frameRef (l154): a click / type target ref only when a type, or a click without x / y.
pub fn uses_ref(op: i64, has_xy: bool) -> bool {
    op == 3 || (op == 1 && !has_xy)
}

// framed (l157): the frame location is known and its origin is null or not local.
pub fn frame_pick(frame_known: bool, origin_null: bool, origin_local: bool) -> bool {
    frame_known && (origin_null || !origin_local)
}

// url (l158-159): framed ? (frame url || top url) : gatedUrl. True when the url is non-empty.
pub fn url_present(framed: bool, frame_url_set: bool, top_url_set: bool, top_gated: bool) -> bool {
    if framed {
        return frame_url_set || top_url_set;
    }
    top_gated
}

// Post-risk ladder of riskGate (l183-193): 0 run, 1 stale, 2 issue a token and ask.
pub fn gate_final(has_grant: bool, matched: bool, takeover: bool, user_turn: bool, human: bool, risks_n: usize, covered: bool) -> i64 {
    if has_grant {
        if takeover || user_turn || human || !matched {
            return 1;
        }
        return 0;
    }
    if risks_n > 0 && covered {
        return 0;
    }
    if risks_n == 0 {
        return 0;
    }
    2
}

// gateUpload (l232-237): the same, with no empty-risk shortcut.
pub fn upload_final(has_grant: bool, matched: bool, takeover: bool, user_turn: bool, human: bool, covered: bool) -> i64 {
    if has_grant {
        if takeover || user_turn || human || !matched {
            return 1;
        }
        return 0;
    }
    if covered {
        return 0;
    }
    2
}

// Signature (l177): `${targetSignature}` plus `|#${nodeId}` when a node id exists, `unknown` without facts.
pub fn target_signature_text(has_facts: bool, sig: &str, has_node: bool, node_id: i64) -> String {
    let mut out = String::with_capacity(sig.len() + 24);
    if !has_facts {
        out.push_str("unknown");
        return out;
    }
    out.push_str(sig);
    if has_node {
        out.push_str("|#");
        out.push_str(&node_id.to_string());
    }
    out
}

// tokenFrame (l181 / l229): `${frameId}|${origin ?? '?'}|${frameKey}` for a frame ref, else the main frame id (or '').
pub fn token_frame_text(has_frame: bool, frame_id: &str, has_origin: bool, origin: &str, key: &str, main_frame: &str) -> String {
    if !has_frame {
        return main_frame.to_string();
    }
    let mut out = String::with_capacity(frame_id.len() + origin.len() + key.len() + 3);
    out.push_str(frame_id);
    out.push('|');
    if has_origin {
        out.push_str(origin);
    } else {
        out.push('?');
    }
    out.push('|');
    out.push_str(key);
    out
}

// The end of item `i` of a joined text: ends[i] clamped into [start, len] (the host builds the ends).
fn end_of(ends: &[i64], i: usize, start: usize, len: usize) -> usize {
    let e = ends[i];
    if e < 0 || (e as usize) > len || (e as usize) < start {
        return start;
    }
    e as usize
}

fn hex_digit(v: u8) -> char {
    if v < 10 {
        (48 + v) as char
    } else {
        (87 + v) as char
    }
}

// JSON.stringify of one text s[lo..hi]: quotes, \\ \" \b \f \n \r \t, other controls as \u00xx, everything else (UTF-8) as is.
fn json_string(out: String, s: &str, lo: usize, hi: usize) -> String {
    let mut o = out;
    o.push('"');
    let mut run: usize = lo;
    let mut i: usize = lo;
    while i < hi {
        let c = byte(s, i);
        if c >= 32 && c != 34 && c != 92 {
            i += 1;
        } else {
            if s.is_char_boundary(run) && s.is_char_boundary(i) {
                o.push_str(&s[run..i]);
            }
            match c {
                34 => o.push_str("\\\""),
                92 => o.push_str("\\\\"),
                8 => o.push_str("\\b"),
                12 => o.push_str("\\f"),
                10 => o.push_str("\\n"),
                13 => o.push_str("\\r"),
                9 => o.push_str("\\t"),
                _ => {
                    o.push_str("\\u00");
                    o.push(hex_digit(c / 16));
                    o.push(hex_digit(c % 16));
                }
            }
            i += 1;
            run = i;
        }
    }
    if s.is_char_boundary(run) && s.is_char_boundary(hi) {
        o.push_str(&s[run..hi]);
    }
    o.push('"');
    o
}

// copies (l226): JSON.stringify([[file, size, sha256], ...]); files and shas are joined texts with cumulative end offsets.
pub fn upload_copies_text(files: &str, ends: &[i64], sizes: &[i64], shas: &str, sha_ends: &[i64]) -> String {
    let mut out = String::with_capacity(files.len() + shas.len() + ends.len() * 24 + 2);
    let nf = byte_len(files);
    let ns = byte_len(shas);
    out.push('[');
    let mut start: usize = 0;
    let mut sha_start: usize = 0;
    let mut i: usize = 0;
    while i < ends.len() && i < sizes.len() && i < sha_ends.len() {
        if i > 0 {
            out.push(',');
        }
        let end = end_of(ends, i, start, nf);
        let sha_end = end_of(sha_ends, i, sha_start, ns);
        out.push('[');
        if files.is_char_boundary(start) && files.is_char_boundary(end) {
            out = json_string(out, files, start, end);
        }
        out.push(',');
        out.push_str(&sizes[i].to_string());
        out.push(',');
        if shas.is_char_boundary(sha_start) && shas.is_char_boundary(sha_end) {
            out = json_string(out, shas, sha_start, sha_end);
        }
        out.push(']');
        start = end;
        sha_start = sha_end;
        i += 1;
    }
    out.push(']');
    out
}
