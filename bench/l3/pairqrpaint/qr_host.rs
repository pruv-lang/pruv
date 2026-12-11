// The judge implements only the host effects. Each call consumes the next oracle event.
use std::cell::RefCell;
use std::io::{self, BufReader, Read};

pub const MATRIX: u64 = 1;
pub const CANVAS: u64 = 2;

pub struct Fixture {
    pub count: usize,
    pub size: usize,
    pub cell: usize,
    pub scale: usize,
}

struct Judge {
    input: BufReader<io::Stdin>,
    case: usize,
    event: usize,
}

thread_local! {
    static JUDGE: RefCell<Judge> = RefCell::new(Judge {
        input: BufReader::new(io::stdin()),
        case: 0,
        event: 0,
    });
}

impl Judge {
    fn word(&mut self) -> usize {
        let mut bytes = [0; 2];
        self.input.read_exact(&mut bytes).unwrap_or_else(|error| {
            panic!("case {} event {}: oracle read: {error}", self.case, self.event);
        });
        u16::from_le_bytes(bytes).into()
    }

    fn expect(&mut self, words: &[usize]) {
        for &expected in words {
            let actual = self.word();
            assert_eq!(actual, expected, "case {} event {}", self.case, self.event);
        }
        self.event += 1;
    }
}

pub fn fixture() -> Option<Fixture> {
    JUDGE.with_borrow_mut(|judge| {
        judge.event = 0;
        match judge.word() {
            0 => {
                assert_eq!(judge.input.read(&mut [0]).unwrap(), 0, "trailing oracle bytes");
                None
            }
            1 => {
                judge.case += 1;
                Some(Fixture {
                    count: judge.word(),
                    size: judge.word(),
                    cell: judge.word(),
                    scale: judge.word(),
                })
            }
            tag => panic!("unexpected fixture tag {tag} after case {}", judge.case),
        }
    })
}

pub fn finish() {
    JUDGE.with_borrow_mut(|judge| judge.expect(&[2]));
}

pub fn scale(canvas: u64, x: usize, y: usize) {
    assert_eq!(canvas, CANVAS);
    JUDGE.with_borrow_mut(|judge| judge.expect(&[3, x, y]));
}

pub fn set_color(canvas: u64, color: &str) {
    assert_eq!(canvas, CANVAS);
    let code = match color {
        "#ffffff" => 0,
        "#000000" => 1,
        _ => panic!("unexpected color {color}"),
    };
    JUDGE.with_borrow_mut(|judge| judge.expect(&[4, code]));
}

pub fn fill_rect(canvas: u64, x: usize, y: usize, width: usize, height: usize) {
    assert_eq!(canvas, CANVAS);
    JUDGE.with_borrow_mut(|judge| judge.expect(&[5, x, y, width, height]));
}

pub fn is_dark(matrix: u64, row: usize, col: usize) -> bool {
    assert_eq!(matrix, MATRIX);
    JUDGE.with_borrow_mut(|judge| {
        judge.expect(&[6, row, col]);
        match judge.word() {
            0 => false,
            1 => true,
            flag => panic!("unexpected matrix answer {flag}"),
        }
    })
}
