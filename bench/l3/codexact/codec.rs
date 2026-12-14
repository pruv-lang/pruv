use std::fmt::Write;
use std::io::BufRead;

struct Input<'a>(std::str::Split<'a, char>);
impl Input<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn opt(&mut self) -> Option<String> {
        let hex = self.0.next().unwrap();
        if hex == "-" {
            return None;
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        Some(String::from_utf8(bytes).unwrap())
    }
    fn string(&mut self) -> String {
        self.opt().unwrap()
    }
    fn rows<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number::<usize>()).map(|_| read(self)).collect()
    }
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
