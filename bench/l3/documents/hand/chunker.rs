#[derive(Clone, Copy)]
pub struct Ocr {
    pub confidence: f64,
    pub blurry: bool,
}
#[derive(Clone, Copy)]
pub enum Loc {
    Page(usize),
    Lines(usize, usize),
    Block(usize, usize),
    Image,
}
pub struct Item {
    pub n: usize,
    pub text: String,
}
pub struct Draft {
    pub loc: Loc,
    pub text: String,
    pub ocr: Option<Ocr>,
}
fn space(c: char) -> bool {
    c == '\u{feff}' || c != '\u{85}' && c.is_whitespace()
}
fn trim_bounds(s: &str) -> (usize, usize) {
    let (mut lo, mut hi) = (0, 0);
    for (i, c) in s.char_indices() {
        if !space(c) {
            if hi == 0 {
                lo = i
            }
            hi = i + c.len_utf8()
        }
    }
    (lo, hi)
}
fn trimmed(s: &str) -> String {
    let (a, b) = trim_bounds(s);
    s[a..b].to_owned()
}
fn cut(s: &str, limit: i64) -> usize {
    let (mut units, mut line, mut word) = (0, 0, 0);
    for (i, c) in s.char_indices() {
        if units == 0 && space(c) {
            continue;
        }
        if units * 2 >= limit {
            if c == '\n' {
                line = i
            }
            if c == ' ' {
                word = i
            }
        }
        units += c.len_utf16() as i64;
        if units > limit {
            return if line > 0 {
                line
            } else if word > 0 {
                word
            } else {
                i
            };
        }
    }
    s.len()
}
pub fn split_text(s: &str, limit: i64) -> Vec<String> {
    let mut out = Vec::new();
    let (mut lo, hi) = trim_bounds(s);
    while lo < hi {
        let at = lo + cut(&s[lo..hi], limit);
        out.push(trimmed(&s[lo..at]));
        lo = at;
    }
    out
}
fn extend(mut out: Vec<Draft>, s: &str, limit: i64, loc: Loc, ocr: Option<Ocr>) -> Vec<Draft> {
    let (mut lo, hi) = trim_bounds(s);
    while lo < hi {
        let at = lo + cut(&s[lo..hi], limit);
        out.push(Draft {
            loc,
            text: trimmed(&s[lo..at]),
            ocr,
        });
        lo = at;
    }
    out
}
pub fn chunk_page(page: usize, s: &str, limit: i64, ocr: Option<Ocr>) -> Vec<Draft> {
    extend(vec![], s, limit, Loc::Page(page), ocr)
}
pub fn chunk_image(s: &str, limit: i64, ocr: Option<Ocr>) -> Vec<Draft> {
    extend(vec![], s, limit, Loc::Image, ocr)
}
fn location(block: bool, a: usize, b: usize) -> Loc {
    if block {
        Loc::Block(a, b)
    } else {
        Loc::Lines(a, b)
    }
}
#[derive(Default)]
struct Group {
    out: Vec<Draft>,
    joined: String,
    size: i64,
    first: usize,
    last: usize,
}
impl Group {
    fn flush(&mut self, block: bool) {
        if self.size > 0 {
            let text = trimmed(&self.joined);
            if !text.is_empty() {
                self.out.push(Draft {
                    loc: location(block, self.first, self.last),
                    text,
                    ocr: None,
                })
            }
            self.joined.clear();
            self.size = 0;
        }
    }
    fn add(&mut self, block: bool, n: usize, s: &str, limit: i64) {
        let units = s.chars().map(|c| c.len_utf16() as i64).sum::<i64>();
        if units > limit {
            self.flush(block);
            self.out = extend(
                std::mem::take(&mut self.out),
                s,
                limit,
                location(block, n, n),
                None,
            );
            return;
        }
        if self.size > 0 && self.size + units + 1 > limit {
            self.flush(block)
        }
        if self.size == 0 {
            self.first = n
        } else {
            self.joined.push('\n')
        }
        self.joined.push_str(s);
        self.size += units + 1;
        self.last = n;
    }
}
pub fn chunk_lines(lines: &[String], limit: i64) -> Vec<Draft> {
    let mut g = Group::default();
    for (i, s) in lines.iter().enumerate() {
        g.add(false, i + 1, s, limit)
    }
    g.flush(false);
    g.out
}
pub fn chunk_blocks(items: &[Item], limit: i64) -> Vec<Draft> {
    let mut g = Group::default();
    for item in items {
        g.add(true, item.n, &item.text, limit)
    }
    g.flush(true);
    g.out
}
