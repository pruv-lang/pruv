#[path = "hand/viewinput.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "id" => {
                let s = $wire.string();
                println!("{}", $lane::id_ok(&s));
            },
            "sha" => {
                let s = $wire.string();
                println!("{}", $lane::sha256_ok(&s));
            },
            "capture" => {
                let s = $wire.string();
                println!("{}", $lane::capture_id_ok(&s));
            },
            "size" => {
                let present = $wire.flag();
                let is_int = $wire.flag();
                let value = $wire.int();
                let max = $wire.int();
                println!("{}", $lane::size_ok(present, is_int, value, max));
            },
            "target" => {
                let is_object = $wire.flag();
                let project_id = $wire.string();
                let source_id = $wire.string();
                let session_string = $wire.flag();
                let workspace_string = $wire.flag();
                println!("{}", $lane::doc_target_ok(is_object, &project_id, &source_id, session_string, workspace_string));
            },
            "view" => {
                let is_object = $wire.flag();
                let kind = $wire.int();
                let sheet_type = $wire.int();
                let sheet = $wire.string();
                let row_p = $wire.flag();
                let row_i = $wire.flag();
                let row = $wire.int();
                let col_p = $wire.flag();
                let col_i = $wire.flag();
                let col = $wire.int();
                let rows_p = $wire.flag();
                let rows_i = $wire.flag();
                let rows = $wire.int();
                let cols_p = $wire.flag();
                let cols_i = $wire.flag();
                let cols = $wire.int();
                let line_p = $wire.flag();
                let line_i = $wire.flag();
                let line = $wire.int();
                let before_p = $wire.flag();
                let before_i = $wire.flag();
                let before = $wire.int();
                let after_p = $wire.flag();
                let after_i = $wire.flag();
                let after = $wire.int();
                println!("{}", $lane::doc_view_ok(is_object, kind, sheet_type, &sheet, row_p, row_i, row, col_p, col_i, col, rows_p, rows_i, rows, cols_p, cols_i, cols, line_p, line_i, line, before_p, before_i, before, after_p, after_i, after));
            },
            "source-change" => {
                let action = $wire.int();
                let project_id = $wire.string();
                let path = $wire.string();
                let is_absolute = $wire.flag();
                let source_id = $wire.string();
                let v = $lane::source_change_code(action, &project_id, &path, is_absolute, &source_id);
                println!("[{},{},{},{},{},{}]", v.code, v.excerpt, v.expect_source,
                         v.remote_outside_ok, v.by_device, v.thumb);
            },
            "source-view" => {
                let action = $wire.int();
                let project_id = $wire.string();
                let session_id = $wire.string();
                let turn_id = $wire.string();
                let s_int = $wire.flag();
                let s = $wire.int();
                let c_int = $wire.flag();
                let c = $wire.int();
                let excerpt = $wire.flag();
                let target_object = $wire.flag();
                let target_project = $wire.string();
                let target_source = $wire.string();
                let session_string = $wire.flag();
                let workspace_string = $wire.flag();
                let view_object = $wire.flag();
                let kind = $wire.int();
                let sheet_type = $wire.int();
                let sheet = $wire.string();
                let row_p = $wire.flag();
                let row_i = $wire.flag();
                let row = $wire.int();
                let col_p = $wire.flag();
                let col_i = $wire.flag();
                let col = $wire.int();
                let rows_p = $wire.flag();
                let rows_i = $wire.flag();
                let rows = $wire.int();
                let cols_p = $wire.flag();
                let cols_i = $wire.flag();
                let cols = $wire.int();
                let line_p = $wire.flag();
                let line_i = $wire.flag();
                let line = $wire.int();
                let before_p = $wire.flag();
                let before_i = $wire.flag();
                let before = $wire.int();
                let after_p = $wire.flag();
                let after_i = $wire.flag();
                let after = $wire.int();
                let expect_type = $wire.int();
                let expect_source = $wire.string();
                let remote_outside_ok = $wire.flag();
                let by_device = $wire.string();
                let v = $lane::source_view_code(action, &project_id, &session_id, &turn_id, s_int, s, c_int, c, excerpt, target_object, &target_project, &target_source, session_string, workspace_string, view_object, kind, sheet_type, &sheet, row_p, row_i, row, col_p, col_i, col, rows_p, rows_i, rows, cols_p, cols_i, cols, line_p, line_i, line, before_p, before_i, before, after_p, after_i, after, expect_type, &expect_source, remote_outside_ok, &by_device);
                println!("[{},{},{},{},{},{}]", v.code, v.excerpt, v.expect_source,
                         v.remote_outside_ok, v.by_device, v.thumb);
            },
            "session-images" => {
                let session_id = $wire.string();
                let v = $lane::session_images_code(&session_id);
                println!("[{},{},{},{},{},{}]", v.code, v.excerpt, v.expect_source,
                         v.remote_outside_ok, v.by_device, v.thumb);
            },
            "browser-stop" => {
                let session_id = $wire.string();
                let turn_id = $wire.string();
                let v = $lane::browser_stop_code(&session_id, &turn_id);
                println!("[{},{},{},{},{},{}]", v.code, v.excerpt, v.expect_source,
                         v.remote_outside_ok, v.by_device, v.thumb);
            },
            "browser-capture" => {
                let session_id = $wire.string();
                let turn_id = $wire.string();
                let capture_id = $wire.string();
                let thumb_type = $wire.int();
                let v = $lane::browser_capture_code(&session_id, &turn_id, &capture_id, thumb_type);
                println!("[{},{},{},{},{},{}]", v.code, v.excerpt, v.expect_source,
                         v.remote_outside_ok, v.by_device, v.thumb);
            },
            _ => panic!("unrecognized operation"),
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn measure(run: impl Fn(usize) -> bool) -> (f64, usize) {
        let start = Instant::now();
        let mut accepted = 0;
        for i in 0..1_000_000 {
            accepted += black_box(run(i)) as usize;
        }
        (start.elapsed().as_secs_f64(), accepted)
    }

    fn compare(name: &str, rounds: usize, hand: impl Fn(usize) -> bool, pruv: impl Fn(usize) -> bool) {
        let mut ratios = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (measure(&hand), measure(&pruv))
            } else {
                let p = measure(&pruv);
                (measure(&hand), p)
            };
            assert_eq!(h.1, p.1);
            ratios.push(p.0 / h.0);
        }
        ratios.sort_by(f64::total_cmp);
        let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
        println!("{name} M: {median:.3}x Pruv/hand");
    }

    let ids = ["abcdef00-1234-ABCD-5678-0123456789ab", "abcdef00-1234-ABCD-5678-0123456789a!"];
    compare("id_ok", rounds,
        |i| hand::id_ok(black_box(ids[i % 2])),
        |i| pruv::id_ok(black_box(ids[i % 2])));
    let captures = ["capture-12345678", "capture-1234567!"];
    compare("capture_id_ok", rounds,
        |i| hand::capture_id_ok(black_box(captures[i % 2])),
        |i| pruv::capture_id_ok(black_box(captures[i % 2])));
    let sheets = ["Sheet1", "한😀"];
    macro_rules! view {
        ($lane:ident, $i:ident) => {
            $lane::doc_view_ok(black_box(true), black_box(2), black_box(1), black_box(sheets[$i % 2]),
                black_box(true), black_box(true), black_box(9_999_999 + ($i % 3) as i64),
                black_box(true), black_box(true), black_box(100_000),
                black_box(true), black_box(true), black_box(1000),
                black_box(true), black_box(true), black_box(200),
                black_box(false), black_box(false), black_box(0),
                black_box(false), black_box(false), black_box(0),
                black_box(false), black_box(false), black_box(0))
        };
    }
    compare("doc_view_ok", rounds, |i| view!(hand, i), |i| view!(pruv, i));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    for line in std::fs::read_to_string(input).unwrap().lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        match lane.as_str() {
            "hand" => decide!(hand, op, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, op, wire),
            _ => panic!("unrecognized lane"),
        }
        assert!(wire.0.next().is_none(), "extra fields for {op}");
    }
}
