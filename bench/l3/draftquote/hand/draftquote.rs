pub fn ecmascript_whitespace(ch: char) -> bool {
    matches!(ch, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}'
        | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}'
        | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

pub fn quoted(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim_start_matches('\n').trim_end_matches(ecmascript_whitespace);
    let mut output = String::new();
    for (index, line) in trimmed.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str("> ");
        output.push_str(line);
        output.truncate(output.trim_end_matches(ecmascript_whitespace).len());
    }
    output
}
