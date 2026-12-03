// LMAP-E hand Rust, piece 1: src/server/service-unit.ts serializeExecStart at Lair 657ef63e.
// Strings are UTF-8 and read as bytes; every cut point is an ASCII byte.

// ------------------------------------------------------------------ service-unit.ts serializeExecStart
// Control: an ExecStart word has a control character (U+0000..U+001F or U+007F).
// TooLong: the quoted words would pass MAX_EXEC_START bytes (V8 throws RangeError near 2^29 units; KD-1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitError {
    Control,
    TooLong,
}

pub const MAX_EXEC_START: usize = 536870888;

pub fn has_control(v: &str) -> bool {
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] < 32 || b[i] == 127 {
            return true;
        }
        i += 1;
    }
    false
}

// Append v with \ -> \\, " -> \", % -> %%, $ -> $$ (the TS replace chain in one pass).
pub fn push_escaped(out: &mut String, v: &str) {
    let b = v.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 92 || c == 34 || c == 37 || c == 36 {
            out.push_str(&v[start..i]);
            if c == 92 {
                out.push_str("\\\\");
            } else if c == 34 {
                out.push_str("\\\"");
            } else if c == 37 {
                out.push_str("%%");
            } else {
                out.push_str("$$");
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&v[start..]);
}

pub fn serialize_exec_start(words: &[String]) -> Result<String, UnitError> {
    let mut cap = 0;
    let mut k = 0;
    while k < words.len() {
        let w = words[k].len() + 3;
        if w > MAX_EXEC_START - cap {
            cap = MAX_EXEC_START;
        } else {
            cap += w;
        }
        k += 1;
    }
    let mut out = String::with_capacity(cap);
    let mut done = 0;
    let mut k = 0;
    while k < words.len() {
        let w = words[k].len() + 3;
        if w > MAX_EXEC_START - done {
            return Err(UnitError::TooLong);
        }
        done += w;
        if has_control(&words[k]) {
            return Err(UnitError::Control);
        }
        if k > 0 {
            out.push(' ');
        }
        out.push('"');
        push_escaped(&mut out, &words[k]);
        out.push('"');
        k += 1;
    }
    Ok(out)
}

// ------------------------------------------------------------------ test drivers (same shape as the Pruv drivers)
// argv[k] = joined[ends[k-1]..ends[k]]; None when the offsets are not ordered char boundaries.
fn argv_of(joined: &str, ends: &[i64]) -> Option<Vec<String>> {
    let mut argv: Vec<String> = Vec::with_capacity(ends.len());
    let mut a = 0usize;
    let mut k = 0;
    while k < ends.len() {
        let b = ends[k];
        if b < a as i64 || b > joined.len() as i64 || !joined.is_char_boundary(b as usize) {
            return None;
        }
        let b = b as usize;
        argv.push(String::from(&joined[a..b]));
        a = b;
        k += 1;
    }
    Some(argv)
}

// "O" + text, "E" for the control error, "L" for too long, "X" for bad offsets.
pub fn exec_start_test(joined: &str, ends: &[i64]) -> String {
    match argv_of(joined, ends) {
        Some(words) => match serialize_exec_start(&words) {
            Ok(s) => {
                let mut out = String::with_capacity(s.len() + 1);
                out.push('O');
                out.push_str(&s);
                out
            }
            Err(UnitError::Control) => String::from("E"),
            Err(UnitError::TooLong) => String::from("L"),
        },
        None => String::from("X"),
    }
}
