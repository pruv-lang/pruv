//! Escape one raw LaunchAgent XML text node.
pub fn transform(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '&' {
            escaped.push_str("&amp;");
        } else if ch == '<' {
            escaped.push_str("&lt;");
        } else if ch == '>' {
            escaped.push_str("&gt;");
        } else {
            escaped.push(ch);
        }
    }
    escaped
}
