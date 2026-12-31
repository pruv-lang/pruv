// pkgs/vt: fixed expectations, the snapshot cap, and hostile input that must give the same result however it is split.
// The differential test against xterm is tests/vt.
const WHOLE: i64 = 1 << 30;

enum Op<'a> {
    Data(&'a [u8]),
    Size(u16, u16),
    Snapshot(bool, u32),
    State,
}

fn script(ops: &[Op]) -> Vec<u8> {
    let mut out = Vec::new();
    for op in ops {
        let (kind, data) = match op {
            Op::Data(d) => (1, d.to_vec()),
            Op::Size(c, r) => (2, [c.to_le_bytes(), r.to_le_bytes()].concat()),
            Op::Snapshot(live, cap) => (4, [&[*live as u8][..], &cap.to_le_bytes()].concat()),
            Op::State => (5, Vec::new()),
        };
        out.push(kind);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
    }
    out
}

fn records(raw: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        let size = u32::from_le_bytes(raw[at + 1..at + 5].try_into().unwrap()) as usize;
        out.push((raw[at], raw[at + 5..at + 5 + size].to_vec()));
        at += 5 + size;
    }
    out
}

fn run(cols: i64, rows: i64, codex: bool, ops: &[Op], chunk: i64) -> Vec<(u8, Vec<u8>)> {
    records(&sol::run(cols, rows, codex, &script(ops), chunk))
}

fn of(records: &[(u8, Vec<u8>)], kind: u8) -> Vec<String> {
    records.iter().filter(|r| r.0 == kind).map(|r| String::from_utf8(r.1.clone()).unwrap()).collect()
}

fn snapshot(input: &[u8], live: bool) -> String {
    of(&run(20, 4, false, &[Op::Data(input), Op::Snapshot(live, 1 << 20)], WHOLE), 5).remove(0)
}

fn expected() {
    assert_eq!(snapshot(b"", false), "\x1b[0m");
    assert_eq!(snapshot(b"ab\x1b[31mcd", false), "ab\x1b[31mcd\x1b[0m");
    assert_eq!(snapshot(b"ab\x1b[31mcd", true), "ab\x1b[31mcd\x1b[0m\x1b[31m");
    assert_eq!(snapshot("한글\r\né".as_bytes(), false), "한글\r\né\x1b[0m");
    // Every screen ends in a style of its own: the current one, or before the alternate screen the one `?1049h` saved.
    assert_eq!(snapshot(b"\x1b[31mA\x1b[0m", false), "\x1b[31mA\x1b[0m\x1b[0m");
    let entered = "\x1b[31mA\x1b[0m\x1b[?1049h\x1b[H\x1b[1CB";
    assert_eq!(snapshot(b"\x1b[31mA\x1b[0m\x1b[?1049hB", false), format!("{entered}\x1b[0m"));
    assert_eq!(snapshot(b"\x1b[31mA\x1b[0m\x1b[?1049hB\x1b[41m", false), format!("{entered}\x1b[41m\x1b[0m"));
    // The alternate screen starts from the default style, and keeps the rows that only hold a background.
    assert_eq!(snapshot(b"\x1b[31mA\x1b[?1049h", false), "\x1b[31mA\x1b[?1049h\x1b[0m\x1b[H\x1b[1C\x1b[31m\x1b[0m");
    // A link underlines the pen, but not the one `?1049h` saved.
    assert_eq!(snapshot(b"\x1b]8;;u\x07\x1b[?1049h", false), "\x1b[?1049h\x1b[H\x1b[4m\x1b[0m");
    let filled = "\x1b[44m\x1b[?1049h\x1b[0m\x1b[2J\x1b[H\x1b[44mB\x1b[19X\r\n\x1b[20X\r\n\x1b[20X\r\n\x1b[20X\x1b[3A\x1b[1C\x1b[0m";
    assert_eq!(snapshot(b"\x1b[44m\x1b[?1049hB", false), filled);
    let r = run(20, 4, false, &[Op::Data(b"ab\x1b[c\x1b[>c\x1b[6n\x1b[?2004$p\x1b]0;hi\x07")], 1);
    assert_eq!(of(&r, 1), ["\x1b[?1;2c", "\x1b[>0;276;0c", "\x1b[1;3R", "\x1b[?2004;2$y"]);
    assert_eq!(of(&r, 2), ["hi"]);
    let r = run(20, 4, true, &[Op::Data(b"\x1b]9;done\x07\x1b]9;Approval needed\x07\x1b]9;4;1\x07")], WHOLE);
    assert_eq!(r.iter().map(|r| r.0).collect::<Vec<_>>(), [3, 4]);
    // A soft-wrapped line is joined again when the screen widens (not the line the cursor is on, as in xterm).
    let r = run(4, 3, false, &[Op::Data(b"abcdefgh\r\n"), Op::Size(8, 3), Op::Snapshot(false, 1000)], WHOLE);
    assert_eq!(of(&r, 5), ["abcdefgh\x1b[1B\x1b[8D\x1b[0m"]);
    let widths = |c: i64| sol::widths(c, c + 1)[0];
    assert_eq!([0x61, 0x301, 0x200d, 0xac00, 0x4e00, 0xff21, 0x1f642, 0x10ffff].map(widths), [1, 0, 0, 2, 2, 2, 2, 1]);
}

fn cap() {
    let mut text = Vec::new();
    for i in 0..3000 {
        text.extend(format!("\x1b[3{}mline {i} of the history\r\n", i % 8).bytes());
    }
    for cap in [4, 5, 64, 500, 5000, 100_000, 1 << 24] {
        for live in [false, true] {
            let r = run(30, 5, false, &[Op::Data(&text), Op::Snapshot(live, cap)], WHOLE);
            let snap = r.iter().find(|r| r.0 == 5).unwrap().1.clone();
            let history = u32::from_le_bytes(r.iter().find(|r| r.0 == 7).unwrap().1[..].try_into().unwrap());
            assert!(snap.len() <= cap as usize, "{} bytes over cap {cap}", snap.len());
            if history == 0 {
                continue;
            }
            assert!(history <= 1001, "{history}");
            let reset = snap.windows(4).rposition(|w| w == b"\x1b[0m").expect("no reset");
            if !live {
                assert_eq!(reset + 4, snap.len());
            }
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn hostile(r: &mut Random) -> Vec<u8> {
    const PARTS: &[&str] = &[
        "\x1b[", "\x1b]", "\x1bP", "\x1b\\", "\x07", "\x18", "\x1b", ";", ":", "?", "$", " ", "!", "#8", "(0",
        "999999999999", "65535", "1", "0", "38;5;", "48;2;", "4:3", "m", "H", "J", "K", "L", "M", "P", "X", "@", "b",
        "r", "h", "l", "s", "u", "S", "T", "I", "Z", "d", "G", "q", "p", "n", "c", "1049", "1047", "6", "7", "8;;u",
        "9;x", "4;1;?", "10;?", "0;t", "\r", "\n", "\x08", "\t", "\x0e", "a", "word ", "한", "🙂", "\u{301}", "\u{200d}",
        "│", "\u{fe0f}", "\u{9b}", "\u{9d}",
    ];
    let mut out = Vec::new();
    for _ in 0..r.below(400) {
        match r.below(20) {
            0 => out.push(r.below(256) as u8),
            1 => out.extend("abcdefghij".repeat(r.below(40)).bytes()),
            2 => out.extend("\r\n".repeat(r.below(30)).bytes()),
            _ => out.extend(PARTS[r.below(PARTS.len())].bytes()),
        }
    }
    out
}

fn random() {
    let mut r = Random(0x9e3779b97f4a7c15);
    for case in 0..400 {
        let (cols, rows) = (r.below(40) as i64 - 2, r.below(12) as i64 - 2);
        let (a, b, c) = (hostile(&mut r), hostile(&mut r), hostile(&mut r));
        let size = Op::Size(r.below(60) as u16, r.below(20) as u16);
        let cap = [4, 100, 2000, 1 << 24][r.below(4)];
        let ops = [
            Op::Data(&a), Op::State, size, Op::Data(&b), Op::Snapshot(true, cap), Op::Size(9, 3), Op::Data(&c),
            Op::Snapshot(false, 1 << 24), Op::State,
        ];
        let whole = run(cols, rows, case % 2 == 0, &ops, WHOLE);
        for chunk in [1, 2, 7] {
            assert!(run(cols, rows, case % 2 == 0, &ops, chunk) == whole, "case {case} split by {chunk}");
        }
    }
}

// Inputs that try to grow one thing without bound.
fn floods() {
    let title = [&b"\x1b]0;"[..], &b"t".repeat(1 << 20), b"\x07ok"].concat();
    let marks = [&b"a"[..], "\u{301}".repeat(1 << 16).as_bytes()].concat();
    let cells = "é\u{301}\u{302}\u{303}".repeat(1 << 16);
    let params = [&b"\x1b["[..], &b"1;".repeat(1 << 16), b"mz"].concat();
    let repeat = b"x\x1b[999999999999b\x1b[999999999999@\x1b[999999999999L\x1b[999999999999S\x1b[999999999999E";
    for input in [&title[..], &marks, cells.as_bytes(), &params, repeat] {
        let r = run(1000, 500, false, &[Op::Data(input), Op::Snapshot(true, 1 << 26)], WHOLE);
        assert!(of(&r, 2).iter().all(|t| t.len() <= 800));
    }
    // Each screen has its own budget of combined characters: filling it on one keeps the text of the other.
    let kept = "a\u{301}\u{302}b\u{303}";
    let full = format!("e{}", "\u{301}".repeat(15)).repeat(1 << 15);
    let input = [kept, "\x1b[?47h", full.as_str(), "\x1b[?47l"].concat();
    let snap = snapshot(input.as_bytes(), false);
    assert!(snap.contains(kept), "{snap:?}");
}

// Text of several code points over the whole scrollback: how many of each line a snapshot still holds in full.
fn whole_cells(cols: i64, text: &str, per_line: usize) -> Vec<usize> {
    let input = vec![text.repeat(per_line); 1040].join("\r\n");
    let r = run(cols, 40, false, &[Op::Data(input.as_bytes()), Op::Snapshot(false, 1 << 26)], WHOLE);
    of(&r, 5)[0].split("\r\n").map(|line| line.matches(text).count()).collect()
}

fn marks() {
    // Decomposed Hangul in every cell of the widest screen stays whole.
    let syllable = "\u{1112}\u{1161}\u{11ab}";
    for (cols, per_line) in [(200, 100), (1000, 500)] {
        assert_eq!(whole_cells(cols, syllable, per_line), vec![per_line; 1040]);
    }
    // More than the budget holds (16 code points in each of 400 cells): the oldest lines lose their marks, the newest
    // keep them.
    let kept = whole_cells(400, &format!("e{}", "\u{301}".repeat(15)), 400);
    assert_eq!(kept.len(), 1040);
    assert_eq!(kept[0], 0);
    assert!(kept[500..].iter().all(|&n| n == 400));
    assert!(kept.windows(2).all(|w| w[0] <= w[1]));
}

fn main() {
    expected();
    cap();
    random();
    floods();
    marks();
    println!("vt ok");
}
