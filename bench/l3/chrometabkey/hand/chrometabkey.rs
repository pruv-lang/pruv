pub struct TabTarget {
    pub browser_id: String,
    pub tab_id: i64,
}

pub fn is_chrome_tab_id(id: &str) -> bool {
    return id.len() >= 7 && id.as_bytes()[0..7] == *b"chrome:";
}

fn last_colon(text: &str) -> Option<usize> {
    let mut at: usize = text.len();
    while at > 0 {
        at = at - 1;
        if text.as_bytes()[at] == 58 {
            return Some(at);
        }
    }
    return None;
}

fn has_non_space(text: &str) -> bool {
    for c in text.chars() {
        let space: bool = ('\u{9}' <= c && c <= '\u{d}')
            || c == '\u{20}' || c == '\u{a0}' || c == '\u{1680}'
            || ('\u{2000}' <= c && c <= '\u{200a}')
            || c == '\u{2028}' || c == '\u{2029}' || c == '\u{202f}'
            || c == '\u{205f}' || c == '\u{3000}' || c == '\u{feff}';
        if !space {
            return true;
        }
    }
    return false;
}

fn canonical_decimal(text: &str) -> bool {
    if text.len() == 0 {
        return false;
    }
    if text.as_bytes()[0] == 48 {
        return text.len() == 1;
    }
    let mut at: usize = 0;
    while at < text.len() {
        let byte: u8 = text.as_bytes()[at];
        if byte < 48 || byte > 57 {
            return false;
        }
        at = at + 1;
    }
    return true;
}

pub fn parse_chrome_tab_id(is_string: bool, id: &str) -> Option<TabTarget> {
    if !is_string || !is_chrome_tab_id(id) {
        return None;
    }
    let rest: &str = &id[7..id.len()];
    match last_colon(rest) {
        Some(at) => {
            let browser: &str = &rest[0..at];
            let decimal: &str = &rest[at + 1..rest.len()];
            if !has_non_space(browser) || !canonical_decimal(decimal) {
                return None;
            }
            match decimal.parse::<i64>().ok() {
                Some(tab_id) => {
                    if at > 0 && tab_id >= 0 && tab_id <= 9007199254740991 {
                        return Some(TabTarget { browser_id: browser.to_owned(), tab_id: tab_id });
                    }
                    return None;
                }
                None => { return None; }
            }
        }
        None => { return None; }
    }
}
