// LMAP-EQ: copied unchanged from bench/l3/pathcmp/hand/pieces.rs (LMAP-Y, Lair 657ef63e path-compare.ts rootOf):
// is_sep, run_end, win32_root (Node win32.parse(path).root length). Only win32_root is made pub for broadscope.rs.

fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}
// End of the run of non-separators (or of separators when `seps`) that starts at i.
fn run_end(b: &[u8], windows: bool, seps: bool, i: usize) -> usize {
    let mut j = i;
    while j < b.len() && is_sep(windows, b[j]) == seps {
        j += 1;
    }
    j
}
// win32.parse(path).root length (Node lib/path.js).
pub fn win32_root(b: &[u8]) -> usize {
    let n = b.len();
    if n == 0 {
        return 0;
    }
    if n == 1 {
        return if is_sep(true, b[0]) { 1 } else { 0 };
    }
    if is_sep(true, b[0]) {
        if !is_sep(true, b[1]) {
            return 1;
        }
        let server = run_end(b, true, false, 2);
        if server == 2 || server == n {
            return 1;
        }
        let gap = run_end(b, true, true, server);
        if gap == n {
            return 1;
        }
        let share = run_end(b, true, false, gap);
        return if share == n { n } else { share + 1 };
    }
    if b[0].is_ascii_alphabetic() && b[1] == b':' {
        return if n >= 3 && is_sep(true, b[2]) { 3 } else { 2 };
    }
    0
}
