// Independent Rust reference for Lair's relativePath decision.
pub fn relative_path(raw: &str) -> Option<String> {
    let text = raw.replace('\\', "/");
    let blank = |part: &str| {
        part.trim_matches(|c| {
            matches!(
                c,
                '\u{0009}'..='\u{000d}'
                    | '\u{0020}'
                    | '\u{00a0}'
                    | '\u{1680}'
                    | '\u{2000}'..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
            )
        })
        .is_empty()
    };
    if blank(&text)
        || text.starts_with('/')
        || matches!(text.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])
        || text.contains('\0')
    {
        return None;
    }

    let mut parts: Vec<_> = text.split('/').collect();
    if parts.iter().any(|part| blank(part) || *part == "..") {
        return None;
    }
    parts.retain(|part| *part != ".");
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}
