//! Writes list and read JSON results, translating their shared binary error format.

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap()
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

/// Write a successful JSON array or object verbatim, or render the error code.
pub fn render_wire_to<W: std::io::Write>(wire: &[u8], out: &mut W) -> std::io::Result<()> {
    fn word(bytes: &[u8]) -> i64 {
        let encoded = i64::from_le_bytes(bytes.try_into().unwrap());
        assert!((0..(1_i64 << 56)).contains(&encoded));
        encoded - 1
    }

    if matches!(wire.first(), Some(b'[' | b'{')) {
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
