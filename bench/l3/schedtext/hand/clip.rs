// LMAP-UV: clippedTaskOutput 687-706 (Lair 8abc683d7 src/backend/schedules.ts), code-point head / tail cut and the omitted count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipMode { Whole, Plain, Collected, Over }
#[derive(Clone, Debug)]
pub struct Clip { pub mode: ClipMode, pub head: String, pub tail: String, pub count: usize }

// UTF-16 units of the whole text are over `cap`.
fn units_over(text: &str, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
        i += 1;
    }
    false
}

fn cp_count(text: &str) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 { count += 1; }
        i += 1;
    }
    count
}

// Byte end of the first `k` code points (the whole text when it has fewer).
fn cp_prefix(text: &str, k: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut seen: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            if seen == k { return cut; }
            seen += 1;
        }
        i += 1;
    }
    n
}

fn head_of(text: &str, keep: usize) -> String {
    let p: usize = cp_prefix(text, keep);
    String::from(&text[0..p])
}

// `chars.slice(-tail).join('')`; `slice(-0)` is the whole list.
fn tail_of(text: &str, tail: usize, total: usize) -> String {
    if tail == 0 || tail >= total { return String::from(text); }
    let p: usize = cp_prefix(text, total - tail);
    String::from(&text[p..text.len()])
}

pub fn clip_output(text: &str, tail: usize, has_notice: bool, has_collected: bool, collected: &str) -> Clip {
    let fits: bool = !units_over(text, 4000);
    if !has_notice && !has_collected && fits {
        return Clip { mode: ClipMode::Whole, head: String::new(), tail: String::new(), count: 0 };
    }
    let total: usize = cp_count(text);
    if has_collected {
        let end_total: usize = cp_count(collected);
        let head: String = head_of(text, 4000 - tail);
        let back: String = tail_of(collected, tail, end_total);
        let mut head_n: usize = 4000 - tail;
        if head_n > total { head_n = total; }
        let mut back_n: usize = tail;
        if tail == 0 || tail >= end_total { back_n = end_total; }
        return Clip { mode: ClipMode::Collected, head, tail: back, count: (total - head_n) + (end_total - back_n) };
    }
    if total <= 4000 {
        return Clip { mode: ClipMode::Plain, head: String::new(), tail: String::new(), count: 0 };
    }
    let head: String = head_of(text, 4000 - tail);
    if tail > 0 {
        let back: String = tail_of(text, tail, total);
        return Clip { mode: ClipMode::Over, head, tail: back, count: total - 4000 };
    }
    Clip { mode: ClipMode::Over, head, tail: String::new(), count: total - 4000 }
}
