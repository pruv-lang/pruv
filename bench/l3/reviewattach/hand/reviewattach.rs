#[derive(Clone, Copy)]
pub struct Span { pub lo: usize, pub hi: usize }

pub fn line_spans(text: &str, doc: bool) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < text.len() {
        let byte = text.as_bytes()[i];
        if byte == 13 || byte == 10 {
            spans.push(Span { lo: start, hi: i });
            i = i + 1;
            if byte == 13 && i < text.len() && text.as_bytes()[i] == 10 {
                i = i + 1;
            }
            start = i;
        } else {
            i = i + 1;
        }
    }
    if !doc || start == 0 || start < text.len() {
        spans.push(Span { lo: start, hi: text.len() });
    }
    return spans;
}

fn clamp(index: i64, n: i64) -> i64 {
    return if index < 0 { 0 } else if index > n { n } else { index };
}

pub fn context_of(n: i64, from: i64, to: i64) -> (i64, i64, i64, i64) {
    return (clamp(from - 3, n), clamp(from - 1, n), clamp(to, n), clamp(to + 2, n));
}

fn same_line(a: &str, x: Span, b: &str, y: Span) -> bool {
    return a.as_bytes()[x.lo..x.hi] == b.as_bytes()[y.lo..y.hi];
}

fn same_context(doc: &str, lines: &Vec<Span>, at: usize, context: &Vec<String>, lo: usize, hi: usize) -> bool {
    let mut i = lo;
    while i < hi {
        let text = &context[i];
        if !same_line(doc, lines[at + (i - lo)], text, Span { lo: 0, hi: text.len() }) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

fn unique(doc: &str, lines: &Vec<Span>, text: &str, range: &Vec<Span>,
          before: &Vec<String>, bl: usize, bh: usize,
          after: &Vec<String>, al: usize, ah: usize) -> i64 {
    let size = range.len();
    let mut at = bh - bl;
    let mut found = 0i64;
    while at + size + (ah - al) <= lines.len() {
        let mut i = 0usize;
        while i < size {
            if !same_line(doc, lines[at + i], text, range[i]) { break; }
            i = i + 1;
        }
        if i == size && same_context(doc, lines, at - (bh - bl), before, bl, bh)
            && same_context(doc, lines, at + size, after, al, ah)
        {
            if found != 0 { return 0; }
            found = (at + 1) as i64;
        }
        at = at + 1;
    }
    return found;
}

pub fn find_unique(doc: &str, text: &str, before: &Vec<String>, after: &Vec<String>) -> i64 {
    let lines = line_spans(doc, true);
    let range = line_spans(text, false);
    return unique(doc, &lines, text, &range, before, 0, before.len(), after, 0, after.len());
}

fn action(start: i64, status: i64) -> i64 {
    return if start == 0 {
        if status == 2 { 2 } else { 1 }
    } else if status == 3 { 3 } else { 0 };
}

pub fn reattach(doc: &str, texts: &Vec<String>, before: &Vec<String>, before_ends: &[i64],
                after: &Vec<String>, after_ends: &[i64], statuses: &[i64]) -> Vec<i64> {
    let lines = line_spans(doc, true);
    let mut result = Vec::new();
    let mut bl = 0usize;
    let mut al = 0usize;
    let mut i = 0usize;
    while i < texts.len() {
        let b = before_ends[i];
        let a = after_ends[i];
        if b < bl as i64 || b > before.len() as i64 || a < al as i64 || a > after.len() as i64 {
            return Vec::new();
        }
        let bh = b as usize;
        let ah = a as usize;
        let text = &texts[i];
        if text.len() >= 1099511627776 { return Vec::new(); }
        let range = line_spans(text, false);
        let start = unique(doc, &lines, text, &range, before, bl, bh, after, al, ah);
        let end = if start == 0 { 0 } else { start + (range.len() as i64) - 1 };
        let verified = if start == 0 { 0 } else { 1 };
        result.push(start);
        result.push(end);
        result.push(verified);
        result.push(action(start, statuses[i]));
        bl = bh;
        al = ah;
        i = i + 1;
    }
    return result;
}
