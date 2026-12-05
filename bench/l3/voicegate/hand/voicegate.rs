#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub at: usize,
    pub count: i64,
}

fn window() -> i64 {
    return 17;
}

fn needed() -> i64 {
    return 10;
}

pub fn new_gate() -> Gate {
    return Gate { at: 0, count: 0 };
}

pub fn new_ring() -> Vec<u8> {
    let spoken = vec![0u8; window() as usize];
    return spoken;
}

pub fn reset(g: &mut Gate, spoken: &mut [u8]) {
    assert!(spoken.len() == 17);
    let n = spoken.len();
    let mut i: usize = 0;
    while i < n {
        spoken[i] = 0;
        i = i + 1;
    }
    g.at = 0;
    g.count = 0;
}

pub fn feed(g: &mut Gate, spoken: &mut [u8], voiced: bool) -> bool {
    assert!(spoken.len() == 17);
    assert!(g.at < 17);
    assert!(0 <= g.count && g.count <= 17);
    let value: i64 = if voiced { 1 } else { 0 };
    let at = g.at;
    g.count = g.count + value - spoken[at] as i64;
    spoken[at] = value as u8;
    g.at = if at + 1 == window() as usize { 0 } else { at + 1 };
    return g.count >= needed();
}

pub fn run(frames: &[bool]) -> Vec<i64> {
    assert!(frames.len() <= 1 << 40);
    let mut g = new_gate();
    let mut spoken = new_ring();
    let mut out = Vec::new();
    let n = frames.len();
    let mut i: usize = 0;
    while i < n {
        if feed(&mut g, &mut spoken, frames[i]) {
            out.push(i as i64);
        }
        i = i + 1;
    }
    return out;
}
