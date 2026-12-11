// LMAP-AGC. Independently written Rust baseline for the Lair WSL drop path.
pub fn wsl_path(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if bytes.len() < 3 {
        return None;
    }

    let drive = bytes[0];
    let upper = (b'A'..=b'Z').contains(&drive);
    let lower = (b'a'..=b'z').contains(&drive);
    if (!upper && !lower) || bytes[1] != b':' || (bytes[2] != b'/' && bytes[2] != b'\\') {
        return None;
    }

    let tail = &path[3..];
    for c in tail.chars() {
        if c == '\n' || c == '\r' || c == '\u{2028}' || c == '\u{2029}' {
            return None;
        }
    }

    let mut output = String::with_capacity(path.len() + 4);
    output.push_str("/mnt/");
    let mut folded = drive;
    if upper {
        folded += 32;
    }
    output.push(char::from(folded));
    output.push('/');
    for c in tail.chars() {
        if c == '\\' {
            output.push('/');
        } else {
            output.push(c);
        }
    }
    Some(output)
}
