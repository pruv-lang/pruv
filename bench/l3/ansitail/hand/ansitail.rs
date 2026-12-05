#![allow(dead_code)]

// Streaming terminal-text cleaner: drop CSI, OSC/DCS/SOS/PM/APC strings and C0/C1/DEL
// controls, keep tab/LF/CR, then fold CR and CRLF to a single LF.
// State: 0 plain, 1 ESC, 2 ESC + intermediate, 3 CSI, 4 control string, 5 control string
// after ESC (possible ST); plus 6 when an LF right after a CR must be skipped.
fn pack(a: i64, skip: bool, e: i64) -> i64
{
  let mut s: i64 = a;
  if skip { s = a + 6; }
  return s * 4 + e;
}
// Emit one kept character c through the CR/LF fold. e: 0 none, 1 the character, 2 a LF.
fn emit(skip: bool, c: i64) -> i64
{
  if skip && c == 10 { return pack(0, false, 0); }
  if c == 13 { return pack(0, true, 2); }
  return pack(0, false, 1);
}
// One step for character class c: an ASCII or U+0080..U+009F code, or 256 for anything else.
// Result is next_state * 4 + emission.
fn trans(st: i64, c: i64) -> i64
{
  let skip: bool = st >= 6;
  let mut a: i64 = st % 6;
  if a == 5 {
    if c == 92 { return pack(0, skip, 0); }
    a = 4;
  }
  if a == 1 || a == 2 {
    if (32..=47).contains(&c) { return pack(2, skip, 0); }
    if a == 1 {
      if c == 91 { return pack(3, skip, 0); }
      if c == 93 || c == 80 || c == 88 || c == 94 || c == 95 { return pack(4, skip, 0); }
    }
    if (48..=126).contains(&c) { return pack(0, skip, 0); }
    a = 0;
  }
  if a == 3 {
    if (64..=126).contains(&c) { return pack(0, skip, 0); }
    return pack(3, skip, 0);
  }
  if a == 4 {
    if c == 7 || c == 156 { return pack(0, skip, 0); }
    if c == 27 { return pack(5, skip, 0); }
    return pack(4, skip, 0);
  }
  if c == 27 { return pack(1, skip, 0); }
  if c == 155 { return pack(3, skip, 0); }
  if c == 157 || c == 144 || c == 159 || c == 158 || c == 152 { return pack(4, skip, 0); }
  if c == 9 || c == 10 || c == 13 { return emit(skip, c); }
  if c < 32 || c == 127 || (128..=159).contains(&c) { return pack(0, skip, 0); }
  return emit(skip, c);
}
// Class of the character starting at byte i.
fn class(s: &str, i: usize) -> i64
{
  let b = s.as_bytes()[i];
  if b < 128 { return i64::from(b); }
  if b == 194 && i + 1 < s.len() {
    if s.as_bytes()[i + 1] < 160 { return i64::from(s.as_bytes()[i + 1]); }
  }
  return 256;
}
// End of the character starting at boundary i.
fn next(s: &str, i: usize) -> usize
{
  let mut j = i + 1;
  while j < s.len() && !s.is_char_boundary(j)
  {
    j = j + 1;
  }
  return j;
}
fn term_plain(state: i64, data: &str) -> String
{
  let mut st: i64 = state;
  let mut out: String = String::with_capacity(data.len());
  let mut i = 0;
  while i < data.len()
  {
    let j = next(data, i);
    let t: i64 = trans(st, class(data, i));
    st = t / 4;
    let e: i64 = t % 4;
    if e == 1 {
      out.push_str(&data[i..j]);
    }
    if e == 2 {
      out.push_str("\n");
    }
    i = j;
  }
  return out;
}
fn term_state(state: i64, data: &str) -> i64
{
  let mut st: i64 = state;
  let mut i = 0;
  while i < data.len()
  {
    st = trans(st, class(data, i)) / 4;
    i = next(data, i);
  }
  return st;
}

struct Cut { start: usize, end: usize }

pub fn display_utf16_max() -> usize { 8000 }

pub fn raw_policy_max() -> usize { 8000 }

fn horizontal(b: u8) -> bool { b == b' ' || b == b'\t' }

fn is_decoration(cp: u32) -> bool {
    cp == 0x2705 || cp == 0x274c || cp == 0x26a0 || cp == 0x2713 ||
    cp == 0x2714 || cp == 0x2717 || cp == 0x2718 || cp == 0x2022 ||
    cp == 0x25cf || cp == 0x2728 || cp == 0x1f680 || cp == 0x1f389 || cp == 0x1f4e6
}

fn decoration_cut(line: &str) -> Cut {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && horizontal(bytes[i]) { i += 1; }
    if i == bytes.len() || !line.is_char_boundary(i) { return Cut { start: 0, end: 0 }; }
    let mut j = next(line, i);
    let mut cp = 0;
    if j - i == 3 {
        cp = (u32::from(bytes[i] & 15) << 12) |
             (u32::from(bytes[i + 1] & 63) << 6) | u32::from(bytes[i + 2] & 63);
    }
    if j - i == 4 {
        cp = (u32::from(bytes[i] & 7) << 18) |
             (u32::from(bytes[i + 1] & 63) << 12) |
             (u32::from(bytes[i + 2] & 63) << 6) | u32::from(bytes[i + 3] & 63);
    }
    if !is_decoration(cp) || (j < bytes.len() && !horizontal(bytes[j])) {
        return Cut { start: 0, end: 0 };
    }
    while j < bytes.len() && horizontal(bytes[j]) { j += 1; }
    if !line.is_char_boundary(j) { return Cut { start: 0, end: 0 }; }
    Cut { start: i, end: j }
}

fn push_stripped(mut out: String, line: &str) -> String {
    let cut = decoration_cut(line);
    out.push_str(&line[..cut.start]);
    out.push_str(&line[cut.end..]);
    out
}

pub fn strip_decoration(line: &str) -> String {
    if line.len() < 3 { return line.to_owned(); }
    let out = String::with_capacity(line.len());
    push_stripped(out, line)
}

fn tail_start(text: &str, budget: usize) -> usize {
    if text.len() <= budget { return 0; }
    let mut end = text.len();
    let mut left = budget;
    while end > 0 && left > 0 {
        let mut start = end - 1;
        while start > 0 && !text.is_char_boundary(start) { start -= 1; }
        let mut units = 1;
        if end - start == 4 { units = 2; }
        if units > left { break; }
        left -= units;
        end = start;
    }
    end
}

fn utf16_units(text: &str) -> usize {
    let mut i = 0;
    let mut units = 0;
    while i < text.len() {
        let j = next(text, i);
        units += 1;
        if j - i == 4 { units += 1; }
        i = j;
    }
    units
}

pub fn trim_utf16_tail(text: &str) -> String {
    let start = tail_start(text, display_utf16_max());
    text[start..].to_owned()
}

pub fn bounded_tail(current: &str, piece: &str) -> String {
    if piece.is_empty() { return current.to_owned(); }
    let budget = raw_policy_max();
    let start = tail_start(piece, budget);
    let mut current_start = current.len();
    if start == 0 {
        let units = utf16_units(piece);
        if units <= budget { current_start = tail_start(current, budget - units); }
    }
    let mut out = String::with_capacity(current.len() - current_start + piece.len() - start);
    out.push_str(&current[current_start..]);
    out.push_str(&piece[start..]);
    out
}

pub fn last_lines(text: &str, count: i64) -> String {
    if count == 0 { return String::new(); }
    let bytes = text.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'\n' && text.is_char_boundary(end - 1) { end -= 1; }
    let mut start = end;
    let mut left = count;
    while start > 0 {
        if bytes[start - 1] == b'\n' && text.is_char_boundary(start) {
            if left == 1 { return text[start..end].to_owned(); }
            left -= 1;
        }
        start -= 1;
    }
    text[..end].to_owned()
}

pub fn sanitize_display(data: &str) -> String {
    let plain = term_plain(0, data);
    let bytes = plain.as_bytes();
    let mut out = String::with_capacity(plain.len());
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && plain.is_char_boundary(i) && plain.is_char_boundary(i + 1) {
            out = push_stripped(out, &plain[start..i]);
            out.push_str("\n");
            start = i + 1;
        }
        i += 1;
    }
    out = push_stripped(out, &plain[start..]);
    let cut = tail_start(&out, display_utf16_max());
    if cut == 0 { return out; }
    out[cut..].to_owned()
}
