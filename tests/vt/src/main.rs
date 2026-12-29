//! Runs test scripts through pkgs/vt (tests/runtime/b9_vt.pruv). Each case on stdin is
//! [i32 cols][i32 rows][u8 codex][u32 chunk][u32 length][script]; each answer is [u32 length][records].
//! `cols == -1` asks for the width of every code point instead.
mod sol;

use std::io::{Read, Write};

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).expect("read cases");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut at = 0;
    let word = |input: &[u8], at: &mut usize| {
        let v = i32::from_le_bytes(input[*at..*at + 4].try_into().unwrap());
        *at += 4;
        v
    };
    while at < input.len() {
        let cols = word(&input, &mut at);
        let rows = word(&input, &mut at);
        let codex = input[at] != 0;
        at += 1;
        let chunk = word(&input, &mut at) as i64;
        let len = word(&input, &mut at) as usize;
        let script = &input[at..at + len];
        at += len;
        let answer = if cols == -1 {
            sol::widths(0, 0x110000)
        } else {
            sol::run(cols as i64, rows as i64, codex, script, chunk)
        };
        out.write_all(&(answer.len() as u32).to_le_bytes()).unwrap();
        out.write_all(&answer).unwrap();
    }
}
