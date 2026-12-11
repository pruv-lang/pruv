// ECMAScript WhiteSpace and LineTerminator, including FEFF and excluding NEL.
fn js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn parse_models(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        // Trimming removes the CR of CRLF without splitting an interior bare CR.
        let name = line.trim_matches(js_whitespace);
        if !name.is_empty() && !out.iter().any(|prior| prior == name) {
            out.push(name.to_owned());
        }
    }
    out
}
