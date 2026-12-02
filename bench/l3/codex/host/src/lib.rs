//! Renders list and error packets. Successful reads already contain the JSON result.

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Text of ref (start,len) at p[at], p[at+1] inside the text bytes; None when absent.
fn text_ref<'a>(p: &[i64], text: &'a [u8], at: usize) -> Option<&'a str> {
    let s = p[at];
    let n = p[at + 1];
    if s < 0 {
        assert!(s == -1 && n == 0, "bad absent ref");
        return None;
    }
    assert!(n >= 0 && (s as usize) + (n as usize) <= text.len(), "ref out of range");
    Some(std::str::from_utf8(&text[s as usize..(s + n) as usize]).expect("packet text is UTF-8"))
}

pub fn error_name(code: i64) -> &'static str {
    match code {
        1 => "input-too-large",
        2 => "internal-invariant",
        3 => "not-found",
        4 => "codex-unsupported",
        5 => "timeout",
        6 => "read-failed",
        7 => "engine-missing",
        _ => "unknown",
    }
}

pub fn render(p: &[i64]) -> String {
    assert!(p.len() >= 3);
    if p[0] != 0 {
        assert!(p.len() as i64 == 3 + p[2]);
        return format!("{{\"error\":{}}}", q(error_name(p[0])));
    }
    assert!(p.len() >= 20 && p[1] == 16, "bad success packet");
    let rw = p[2] as usize;
    let bl = p[3] as usize;
    assert!(p.len() == 20 + rw + bl, "bad packet length");
    let meta = &p[4..20];
    let rows = &p[20..20 + rw];
    let text: Vec<u8> = p[20 + rw..].iter().map(|&x| x as u8).collect();
    assert!(meta[0] == 1 && meta[1] == 0, "bad list metadata");
    render_list(meta, rows, &text)
}

/// Write the JSON result, translating the binary error packet when a read fails.
pub fn render_wire_to<W: std::io::Write>(wire: &[u8], out: &mut W) -> std::io::Result<()> {
    fn word(bytes: &[u8]) -> i64 {
        let encoded = i64::from_le_bytes(bytes.try_into().unwrap());
        assert!((0..(1_i64 << 56)).contains(&encoded));
        encoded - 1
    }

    if wire.first() == Some(&b'{') {
        return out.write_all(wire);
    }
    assert!(wire.len() >= 24);
    let code = word(&wire[0..8]);
    let detail_len = usize::try_from(word(&wire[16..24])).unwrap();
    assert_eq!(wire.len() - 24, detail_len);
    write!(out, "{{\"error\":{}}}", q(error_name(code)))
}

pub fn render_wire(wire: &[u8]) -> String {
    let mut out = Vec::new();
    render_wire_to(wire, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn render_list(meta: &[i64], rows: &[i64], text: &[u8]) -> String {
    let count = meta[3] as usize;
    assert!(meta[10] == 9 && rows.len() == 9 * count);
    let mut items = Vec::new();
    for j in 0..count {
        let b = 9 * j;
        let mut s = String::from("{");
        s.push_str(&format!("\"thread\":{}", q(text_ref(rows, text, b).expect("thread"))));
        s.push_str(&format!(",\"title\":{}", q(text_ref(rows, text, b + 2).expect("title"))));
        if let Some(u) = text_ref(rows, text, b + 4) {
            s.push_str(&format!(",\"updatedAt\":{}", q(u)));
        }
        if let Some(pa) = text_ref(rows, text, b + 6) {
            s.push_str(&format!(",\"path\":{}", q(pa)));
        }
        match rows[b + 8] {
            -1 => {}
            0 => s.push_str(",\"origin\":\"other\""),
            1 => s.push_str(",\"origin\":\"lair\""),
            _ => panic!("bad origin"),
        }
        s.push('}');
        items.push(s);
    }
    format!("[{}]", items.join(","))
}
