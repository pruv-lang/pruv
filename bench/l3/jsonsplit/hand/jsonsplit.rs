// Byte boundary scanner for Lair's jsonArrayElements.
pub struct Split {
    pub phase: i64,
    pub first: bool,
    pub opened: bool,
    pub started: bool,
    pub after_comma: bool,
    pub depth: i64,
    pub in_string: bool,
    pub escape: bool,
    pub overflow: bool,
    pub size: i64,
}

pub fn new_split() -> Split {
    return Split {
        phase: 0, first: true, opened: false, started: false, after_comma: false,
        depth: 0, in_string: false, escape: false, overflow: false, size: 0,
    };
}

fn is_space(b: u8) -> bool {
    return b == 32 || b == 9 || b == 10 || b == 13;
}

fn reset(state: &mut Split) {
    state.started = false;
    state.depth = 0;
    state.in_string = false;
    state.escape = false;
    state.overflow = false;
    state.size = 0;
}

fn add_size(state: &mut Split, count: i64, max_bytes: i64) {
    if !state.overflow {
        state.size = state.size + count;
        if state.size > max_bytes {
            state.overflow = true;
            state.size = 0;
        }
    }
}

pub fn feed(state: &mut Split, chunk: &[u8], max_bytes: i64) -> Vec<i64> {
    let mut w = Vec::new();
    if state.phase != 0 {
        return w;
    }
    let n = chunk.len();
    let mut i = 0;
    if state.first && n > 0 {
        state.first = false;
        if n >= 3 && chunk[0] == 239 && chunk[1] == 187 && chunk[2] == 191 {
            i = 3;
        }
    }
    let mut seg = 0;
    while i < n {
        let at = i;
        let b = chunk[at];
        i = i + 1;
        let mut kind = 0;
        let mut start = at;
        let mut closes = false;
        if !state.opened {
            if is_space(b) {
                continue;
            }
            if b != 91 {
                kind = 5;
                state.phase = 2;
            } else {
                state.opened = true;
            }
        } else {
            if !state.started {
                if is_space(b) {
                    continue;
                }
                if b == 93 {
                    closes = true;
                    if state.after_comma {
                        kind = 2;
                    }
                } else if b == 44 {
                    kind = 2;
                    state.after_comma = true;
                } else {
                    state.started = true;
                    seg = at;
                    state.after_comma = false;
                }
            }
            if state.started {
                if state.in_string {
                    if state.escape {
                        state.escape = false;
                    } else if b == 92 {
                        state.escape = true;
                    } else if b == 34 {
                        state.in_string = false;
                    }
                } else if b == 34 {
                    state.in_string = true;
                } else if b == 91 || b == 123 {
                    if state.depth < 4611686018427387904 {
                        state.depth = state.depth + 1;
                    }
                } else if (b == 93 || b == 125) && state.depth > 0 {
                    state.depth = state.depth - 1;
                } else if state.depth == 0 && (b == 44 || b == 93) {
                    add_size(state, (at - seg) as i64, max_bytes);
                    kind = 1;
                    if state.overflow {
                        kind = 3;
                    }
                    start = seg;
                    reset(state);
                    closes = b == 93;
                    state.after_comma = !closes;
                }
            }
        }
        if kind != 0 {
            w.push(kind);
            w.push(start as i64);
            w.push(at as i64);
        }
        if closes {
            w.push(4);
            w.push(at as i64);
            w.push(at as i64);
            state.phase = 1;
        }
        if state.phase != 0 {
            return w;
        }
    }
    if state.started {
        add_size(state, (n - seg) as i64, max_bytes);
        if !state.overflow {
            w.push(6);
            w.push(seg as i64);
            w.push(n as i64);
        }
    }
    return w;
}

pub fn end_of_input(state: Split) -> i64 {
    if state.phase == 1 {
        return 0;
    }
    if state.phase == 2 {
        return 2;
    }
    return 1;
}

pub fn json_element_limit() -> i64 {
    return 33554432;
}
