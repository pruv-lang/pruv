#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::io::{self, BufRead};
use std::str::SplitWhitespace;

fn float(word: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(word, 16).unwrap())
}

fn dimensions(words: &mut SplitWhitespace<'_>) -> Option<[f64; 4]> {
    let first = words.next().unwrap();
    if first == "-" {
        return None;
    }
    Some([float(first), float(words.next().unwrap()), float(words.next().unwrap()), float(words.next().unwrap())])
}

fn number(value: f64) -> String {
    if value == 0.0 { "0".into() } else { value.to_string() }
}

fn css(x: f64, y: f64) -> String {
    format!("translate({}px, {}px)", number(x), number(y))
}

fn point(x: f64, y: f64) -> String {
    format!("{:016x} {:016x}", x.to_bits(), y.to_bits())
}

struct Display {
    cursor: String,
    rect: [String; 3],
    pending_box_timer: bool,
}

impl Display {
    fn new() -> Self {
        Self { cursor: "-".into(), rect: std::array::from_fn(|_| "-".into()), pending_box_timer: false }
    }
}

macro_rules! trace {
    ($lane:ident, $input:expr) => {{
        use $lane::{Action, BoxUpdate, Point, Previous, Rect, Sample, Size};
        let mut ops = $input.split('/');
        let draw = ops.next().unwrap() == "1";
        let mut previous = Previous { last: None, shown_at: None, hidden: true, idle: false, box_hidden: true };
        let mut display = Display::new();
        let mut result = Vec::new();
        for op in ops {
            let mut words = op.split_whitespace();
            let op = words.next().unwrap();
            let size = if op == "b" { None } else {
                dimensions(&mut words).map(|[page_w, page_h, w, h]| Size { page_w, page_h, w, h })
            };
            let mut writes = Vec::new();
            let mut motion = "-".to_string();
            let projection = match op {
                "p" => {
                    let x = float(words.next().unwrap());
                    let y = float(words.next().unwrap());
                    let action = match words.next().unwrap() {
                        "click" => Action::Click,
                        "type" => Action::Type,
                        "move" => Action::Move,
                        "press" => Action::Press,
                        "scroll" => Action::Scroll,
                        _ => unreachable!(),
                    };
                    let rect = dimensions(&mut words).map(|[x, y, w, h]| Rect { at: Point { x, y }, w, h });
                    $lane::place(previous, Sample { at: Point { x, y }, action, rect }, size, draw)
                }
                "r" => $lane::resize_projection(previous, size),
                "b" => {
                    if display.pending_box_timer {
                        previous.box_hidden = true;
                        display.pending_box_timer = false;
                        writes.push("B.hidden");
                    }
                    None
                }
                _ => unreachable!(),
            };
            if let Some(new) = projection {
                previous.last = Some(new.last);
                previous.shown_at = Some(new.shown_at);
                if let Some(from) = new.motion_from {
                    motion = css(from.x, from.y);
                }
                display.cursor = css(new.cursor.x, new.cursor.y);
                writes.push("C.transform");
                if op == "p" {
                    previous.hidden = false;
                    writes.push("L.hidden");
                }
                match new.box_update {
                    BoxUpdate::Keep => {}
                    BoxUpdate::Hide => {
                        previous.box_hidden = true;
                        writes.push("B.hidden");
                    }
                    BoxUpdate::Show(b) => {
                        display.rect = [css(b.at.x, b.at.y), format!("{}px", number(b.w)), format!("{}px", number(b.h))];
                        if op == "p" {
                            display.pending_box_timer = true;
                        }
                        previous.box_hidden = false;
                        writes.extend(["B.transform", "B.width", "B.height", "B.hidden"]);
                    }
                }
            }
            let last = previous.last.map_or_else(|| "-".into(), |s| {
                let action = match s.action {
                    Action::Move => "move",
                    Action::Click => "click",
                    Action::Type => "type",
                    Action::Scroll => "scroll",
                    Action::Press => "press",
                };
                let rect = s.rect.map_or_else(|| "-".into(), |r| {
                    format!("{} {:016x} {:016x}", point(r.at.x, r.at.y), r.w.to_bits(), r.h.to_bits())
                });
                format!("{} {action} {rect}", point(s.at.x, s.at.y))
            });
            let shown = previous.shown_at.map_or_else(|| "-".into(), |p| point(p.x, p.y));
            result.push(format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}", display.cursor, display.rect[0], display.rect[1],
                display.rect[2], previous.hidden as u8, previous.box_hidden as u8, last, shown, motion,
                if writes.is_empty() { "-".into() } else { writes.join(",") }));
        }
        result.join(";")
    }};
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}\t{}", trace!(hand, line), trace!(sol, line));
    }
}
