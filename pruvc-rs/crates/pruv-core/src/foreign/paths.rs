//! Rust paths named by trusted declarations.

pub(super) fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

/// fullmatch of `::[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*`
pub(super) fn path_ok(path: &str) -> bool {
    match path.strip_prefix("::") {
        Some(rest) => rest.split("::").all(is_ident),
        None => false,
    }
}
