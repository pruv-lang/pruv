pub fn doc_of(url: &str) -> &str {
    let end = url.find('#').unwrap_or(url.len());
    &url[..end]
}
