pub fn dirname(path: &str) -> &str {
    let end = path.rfind('/').unwrap_or(0);
    &path[..end]
}
