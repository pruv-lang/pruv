use std::fmt::Write;

pub fn range_text(pages: &[i64]) -> String {
    let mut out = String::new();
    let mut first = 0;
    while first < pages.len() {
        let mut last = first;
        while last + 1 < pages.len() && pages[last + 1] == pages[last] + 1 {
            last += 1;
        }
        if first != 0 {
            out.push_str(", ");
        }
        write!(out, "{}", pages[first]).expect("writing to String cannot fail");
        if first != last {
            out.push('~');
            write!(out, "{}", pages[last]).expect("writing to String cannot fail");
        }
        out.push_str("쪽");
        first = last + 1;
    }
    out
}
