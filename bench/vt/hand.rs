//! Hand Rust doing the job bench.pruv does with pkgs/vt: the same decisions for every sequence the data of run.py
//! holds (text, CR LF, SGR, cursor position, erase, scroll region, the alternate screen, resize with reflow and the
//! snapshot). Sequences outside that set are not handled. run.py appends the width table of pkgs/vt.
use std::collections::VecDeque;

const NULL: u32 = 33554432; // nothing, one cell wide
const COMBINED: u32 = 16777216; // the low part of content points into the pool of several code points
const UNIT: u32 = 33554432; // content / UNIT is the width
const POOL_FIRST: usize = 2 << 20; // the pool is compacted when it first passes this
const POOL_MAX: usize = 16 << 20;
const KEEP: usize = 12 << 20; // compaction keeps at most this much

const CM: u32 = 50331648;
const CM_P16: u32 = 16777216;
const CM_P256: u32 = 33554432;
const CM_RGB: u32 = 50331648;
const COLOR: u32 = 67108863;
const INVERSE: u32 = 67108864;
const BOLD: u32 = 134217728;
const UNDERLINE: u32 = 268435456;
const BLINK: u32 = 536870912;
const INVISIBLE: u32 = 1073741824;
const STRIKE: u32 = 2147483648;
const ITALIC: u32 = 67108864;
const DIM: u32 = 134217728;
const EXTENDED: u32 = 268435456;
const OVERLINE: u32 = 1073741824;
const HOLLOW: u32 = 2147483648;

#[derive(Clone, Copy)]
struct Cell {
    content: u32,
    fg: u32,
    bg: u32,
}

impl Cell {
    fn width(self) -> usize {
        (self.content / UNIT) as usize
    }
    fn has_content(self) -> bool {
        self.content % UNIT != 0
    }
}

struct Line {
    cells: Vec<Cell>,
    wrapped: bool,
}

impl Line {
    fn blank(cols: usize, fg: u32, bg: u32) -> Line {
        Line { cells: vec![Cell { content: NULL, fg, bg }; cols], wrapped: false }
    }
    fn trimmed_len(&self) -> usize {
        for (i, c) in self.cells.iter().enumerate().rev() {
            if c.has_content() {
                return i + c.width();
            }
        }
        0
    }
    // blanks [start, end), also the other half of a wide character cut at either side
    fn replace(&mut self, start: usize, end: usize, fg: u32, bg: u32) {
        let cols = self.cells.len();
        let blank = Cell { content: NULL, fg, bg };
        if start > 0 && start <= cols && self.cells[start - 1].width() == 2 {
            self.cells[start - 1] = blank;
        }
        if end > 0 && end < cols && self.cells[end - 1].width() == 2 {
            self.cells[end] = blank;
        }
        let end = end.min(cols);
        if start < end {
            self.cells[start..end].fill(blank);
        }
    }
}

struct Buf {
    cols: usize,
    rows: usize,
    cap: usize,
    lines: VecDeque<Line>,
    ybase: usize,
    x: usize, // may be cols: a wrap is pending
    y: usize,
    top: usize,
    bot: usize,
    saved_y: usize,
    saved_fg: u32,
    saved_bg: u32,
    pool: Vec<u8>, // the text of the cells with more than one code point
    pool_limit: usize,
}

impl Buf {
    fn new(cols: usize, rows: usize, cap: usize) -> Buf {
        Buf { cols, rows, cap, lines: VecDeque::new(), ybase: 0, x: 0, y: 0, top: 0, bot: rows - 1, saved_y: 0, saved_fg: 0, saved_bg: 0, pool: Vec::new(), pool_limit: POOL_FIRST }
    }
    fn push_line(&mut self, fg: u32, bg: u32, wrapped: bool) {
        if self.lines.len() < self.cap {
            let mut line = Line::blank(self.cols, fg, bg);
            line.wrapped = wrapped;
            self.lines.push_back(line);
        } else {
            let mut line = self.lines.pop_front().unwrap();
            line.cells.fill(Cell { content: NULL, fg, bg });
            line.wrapped = wrapped;
            self.lines.push_back(line);
        }
    }
    fn fill_viewport(&mut self, fg: u32, bg: u32) {
        if self.lines.is_empty() {
            for _ in 0..self.rows {
                self.push_line(fg, bg, false);
            }
        }
    }
    fn cur(&mut self) -> &mut Line {
        let i = self.ybase + self.y;
        &mut self.lines[i]
    }
    // the region moves up one line; from the top of the screen the line goes to the scrollback
    fn scroll(&mut self, bg: u32, wrap: bool) {
        let top = self.ybase + self.top;
        let bottom = self.ybase + self.bot;
        if self.top != 0 {
            let mut line = self.lines.remove(top).unwrap();
            line.cells.fill(Cell { content: NULL, fg: 0, bg });
            line.wrapped = wrap;
            self.lines.insert(bottom, line);
            return;
        }
        let full = self.lines.len() >= self.cap;
        let inside = bottom != self.lines.len() - 1;
        self.push_line(0, bg, wrap);
        if inside {
            let line = self.lines.pop_back().unwrap();
            self.lines.insert(if full { bottom } else { bottom + 1 }, line);
        }
        if !full {
            self.ybase += 1;
        }
    }
    fn restrict(&mut self, max_x: usize) {
        self.x = self.x.min(max_x);
        self.y = self.y.min(self.rows - 1);
    }
    fn set_cursor(&mut self, x: i64, y: i64) {
        self.x = x.clamp(0, self.cols as i64 - 1) as usize;
        self.y = y.clamp(0, self.rows as i64 - 1) as usize;
    }
}

#[derive(Default)]
struct Pen {
    fg: u32,
    bg: u32,
    ul: u32,
}

impl Pen {
    fn update_extended(&mut self) {
        self.bg &= !HOLLOW;
        if self.ul != 0 {
            self.bg |= EXTENDED;
        } else {
            self.bg &= !EXTENDED;
        }
    }
    fn underline(&mut self, style: u32) {
        self.ul = style;
        self.fg |= UNDERLINE;
        if style == 0 {
            self.fg &= !UNDERLINE;
        }
        self.update_extended();
    }
    fn plain(&mut self) {
        self.fg = 0;
        self.bg = 0;
        self.ul = 0;
        self.update_extended();
    }
    fn sgr(&mut self, params: &[i64]) {
        if params.len() == 1 && params[0] == 0 {
            self.plain();
            return;
        }
        let mut i = 0;
        while i < params.len() {
            let v = params[i] as u32;
            match v {
                30..=37 => self.fg = (self.fg & !COLOR) | (CM_P16 + v - 30),
                40..=47 => self.bg = (self.bg & !COLOR) | (CM_P16 + v - 40),
                90..=97 => self.fg = (self.fg & !COLOR) | (CM_P16 + 8 + v - 90),
                100..=107 => self.bg = (self.bg & !COLOR) | (CM_P16 + 8 + v - 100),
                0 => self.plain(),
                1 => self.fg |= BOLD,
                3 => self.bg |= ITALIC,
                4 => {
                    self.fg |= UNDERLINE;
                    self.underline(1);
                }
                5 => self.fg |= BLINK,
                7 => self.fg |= INVERSE,
                8 => self.fg |= INVISIBLE,
                9 => self.fg |= STRIKE,
                2 => self.bg |= DIM,
                21 => self.underline(2),
                22 => {
                    self.fg &= !BOLD;
                    self.bg &= !DIM;
                }
                23 => self.bg &= !ITALIC,
                24 => {
                    self.fg &= !UNDERLINE;
                    self.underline(0);
                }
                25 => self.fg &= !BLINK,
                27 => self.fg &= !INVERSE,
                28 => self.fg &= !INVISIBLE,
                29 => self.fg &= !STRIKE,
                39 => self.fg &= !COLOR,
                49 => self.bg &= !COLOR,
                38 | 48 => {
                    let at = |k: usize| params.get(i + k).map_or(0, |&p| p.max(0) as u32);
                    let color = match at(1) {
                        5 => Some((CM_P256 + (at(2) & 255), 2)),
                        2 => Some((CM_RGB + ((at(2) & 255) << 16) + ((at(3) & 255) << 8) + (at(4) & 255), 4)),
                        _ => None,
                    };
                    if let Some((color, used)) = color {
                        let word = if v == 38 { &mut self.fg } else { &mut self.bg };
                        *word = (*word & !COLOR) | color;
                        i += used;
                    }
                }
                53 => self.bg |= OVERLINE,
                55 => self.bg &= !OVERLINE,
                59 => self.update_extended(),
                _ => {}
            }
            i += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Ground,
    Escape,
    CsiEntry,
    CsiParam,
    CsiIgnore,
}

struct Terminal {
    state: State,
    private: bool,
    params: [i64; 32],
    n: usize,
    act: Buf,
    other: Buf,
    alt: bool,
    cols: usize,
    rows: usize,
    pen: Pen,
    cursor_hidden: bool,
    wrap: bool,
    join: u32,
    insert: bool,
    charset: u32,
    need: u32,
    acc: u32,
    lo: u8,
    hi: u8,
    tail_on: bool,
    tail: Vec<u8>,
}

impl Terminal {
    fn new(cols: usize, rows: usize) -> Terminal {
        let mut act = Buf::new(cols, rows, rows + 1000);
        act.fill_viewport(0, 0);
        Terminal {
            state: State::Ground,
            private: false,
            params: [0; 32],
            n: 1,
            act,
            other: Buf::new(cols, rows, rows),
            alt: false,
            cols,
            rows,
            pen: Pen::default(),
            cursor_hidden: false,
            wrap: true,
            join: 0,
            insert: std::hint::black_box(false),
            charset: std::hint::black_box(0),
            need: 0,
            acc: 0,
            lo: 0,
            hi: 0,
            tail_on: false,
            tail: Vec::new(),
        }
    }

    fn print(&mut self, cp: u32) {
        let (f, g) = (self.pen.fg, self.pen.bg);
        let cp = if cp < 127 && self.charset != 0 { translate(self.charset, cp) } else { cp };
        let join = self.join;
        let mut w = width(cp as i64) as usize;
        let mut joined = false;
        if w == 0 && join != 0 {
            let old_w = (join % 8 / 2) as usize;
            if old_w != 0 {
                w = old_w;
                joined = true;
            } else {
                self.join = 0;
            }
        }
        let insert = self.insert;
        let b = &mut self.act;
        let blank = Cell { content: NULL, fg: f, bg: g };
        if join < 8 && b.x > 0 {
            let x = b.x;
            let line = b.cur();
            if line.cells[x - 1].width() == 2 {
                line.cells[x - 1] = blank;
            }
        }
        let state = 2 * w as u32;
        // A combining character stays on the line of the cell it joins.
        if !joined && b.x + w > b.cols {
            if self.wrap {
                let old_col = b.x;
                b.x = 0;
                let mut scrolled = true;
                if b.y == b.bot {
                    b.scroll(g & COLOR, true);
                } else {
                    scrolled = b.y < b.rows - 1;
                    if scrolled {
                        b.y += 1;
                    }
                    b.cur().wrapped = true;
                }
                let from = b.ybase + b.y - scrolled as usize;
                if old_col < b.cols {
                    b.lines[from].cells[old_col..].fill(blank);
                }
            } else {
                b.x = b.cols - 1;
                if w == 2 {
                    let x = b.x;
                    let line = b.cur();
                    if line.cells[x].width() == 0 && !line.cells[x].has_content() {
                        line.cells[x] = blank;
                    }
                    self.join = state + 8;
                    return;
                }
            }
        }
        let cols = b.cols;
        if joined && b.x > 0 {
            if b.pool.len() > b.pool_limit - 128 {
                compact(b);
            }
            let x = b.x;
            let i = b.ybase + b.y;
            let line = &mut b.lines[i];
            let at = if line.cells[x - 1].width() != 0 { x - 1 } else { x - 2 };
            combine(&mut b.pool, &mut line.cells[at], w as u32, cp);
            self.join = state + 1;
            return;
        }
        let mut x = b.x;
        let line = b.cur();
        if insert {
            line.cells[x..].rotate_right(w);
        }
        line.cells[x] = Cell { content: w as u32 * UNIT + cp, fg: f, bg: g };
        if x < cols {
            x += 1;
        }
        if w == 2 && x < cols {
            line.cells[x] = Cell { content: 0, fg: f, bg: g };
            x += 1;
        }
        if x < cols && line.cells[x].width() == 0 && !line.cells[x].has_content() {
            line.cells[x] = blank;
        }
        b.x = x;
        self.join = state;
    }

    fn line_feed(&mut self) {
        let bg = self.pen.bg & COLOR;
        let b = &mut self.act;
        if b.y == b.bot {
            b.scroll(bg, false);
        } else if b.y < b.rows - 1 {
            b.y += 1;
            b.cur().wrapped = false;
        }
        if b.x >= b.cols {
            b.x -= 1;
        }
    }

    fn param(&self, i: usize) -> i64 {
        if i < self.n {
            self.params[i]
        } else {
            0
        }
    }

    fn erase_line(&mut self, mode: i64) {
        let bg = self.pen.bg & COLOR;
        let b = &mut self.act;
        b.restrict(b.cols);
        let (x, cols) = (b.x, b.cols);
        let line = b.cur();
        match mode {
            0 => {
                line.replace(x, cols, 0, bg);
                if x == 0 {
                    line.wrapped = false;
                }
            }
            1 => line.replace(0, x + 1, 0, bg),
            2 => {
                line.replace(0, cols, 0, bg);
                line.wrapped = false;
            }
            _ => {}
        }
    }

    fn erase_display(&mut self, mode: i64) {
        let bg = self.pen.bg & COLOR;
        let b = &mut self.act;
        b.restrict(b.cols);
        if mode == 2 {
            for j in (0..b.rows).rev() {
                let i = b.ybase + j;
                let line = &mut b.lines[i];
                line.cells.fill(Cell { content: NULL, fg: 0, bg });
                line.wrapped = false;
            }
        }
    }

    fn margins(&mut self) {
        let (p0, p1) = (self.param(0), self.param(1));
        let top = if p0 <= 0 { 1 } else { p0 as usize };
        let bottom = if self.n < 2 || p1 > self.rows as i64 || p1 <= 0 { self.rows } else { p1 as usize };
        if bottom > top {
            self.act.top = top - 1;
            self.act.bot = bottom - 1;
            self.act.set_cursor(0, 0);
        }
    }

    fn private_mode(&mut self, m: i64, on: bool) {
        match m {
            7 => self.wrap = on,
            25 => self.cursor_hidden = !on,
            1049 if on && !self.alt => {
                self.act.saved_y = self.act.ybase + self.act.y;
                (self.act.saved_fg, self.act.saved_bg) = (self.pen.fg, self.pen.bg);
                self.other.fill_viewport(0, self.pen.bg & COLOR);
                self.other.x = self.act.x;
                self.other.y = self.act.y;
                std::mem::swap(&mut self.act, &mut self.other);
                self.alt = true;
            }
            _ => {}
        }
    }

    fn csi(&mut self, last: u8) {
        if self.private {
            if last == b'h' || last == b'l' {
                for i in 0..self.n {
                    let m = self.params[i];
                    self.private_mode(m, last == b'h');
                }
            }
            return;
        }
        match last {
            b'm' => self.pen.sgr(&self.params[..self.n]),
            b'H' => {
                let p0 = self.param(0);
                let row = if p0 <= 0 { 1 } else { p0 };
                let col = if self.n >= 2 && self.param(1) > 0 { self.param(1) } else { 1 };
                self.act.set_cursor(col - 1, row - 1);
            }
            b'J' => self.erase_display(self.param(0)),
            b'K' => self.erase_line(self.param(0)),
            b'r' => self.margins(),
            _ => {}
        }
    }

    // the unfinished sequence at the end of the output, kept for a live snapshot
    fn track(&mut self, c: u32) {
        if c == 27 {
            self.tail.clear();
            self.tail_on = true;
        }
        if !self.tail_on {
            return;
        }
        if self.tail.len() >= 65536 {
            self.tail.clear();
            self.tail_on = false;
            return;
        }
        let mut utf8 = [0u8; 4];
        let ch = char::from_u32(c).unwrap_or('\u{fffd}');
        self.tail.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
        let chars = self.tail.len();
        let done = chars >= 2 && (self.tail[1] != b'[' || (chars >= 3 && (64..=126).contains(&c)));
        if done {
            self.tail.clear();
            self.tail_on = false;
        }
    }

    fn feed(&mut self, c: u32) {
        self.track(c);
        match self.state {
            State::Ground => {
                if (32..127).contains(&c) || c >= 160 {
                    self.print(c);
                    return;
                }
                match c {
                    10..=12 => self.line_feed(),
                    13 => self.act.x = 0,
                    27 => {
                        self.enter_escape();
                        return;
                    }
                    _ => {}
                }
                if c == 127 {
                    return;
                }
            }
            State::Escape => {
                if c == b'[' as u32 {
                    self.clear();
                    self.state = State::CsiEntry;
                } else {
                    self.state = State::Ground;
                    self.join = 0;
                }
                return;
            }
            State::CsiEntry | State::CsiParam => {
                match c {
                    48..=57 => {
                        let p = &mut self.params[self.n - 1];
                        *p = (*p * 10 + (c - 48) as i64).min(2147483647);
                        self.state = State::CsiParam;
                    }
                    59 => {
                        if self.n < 32 {
                            self.params[self.n] = 0;
                            self.n += 1;
                        }
                        self.state = State::CsiParam;
                    }
                    63 if self.state == State::CsiEntry => {
                        self.private = true;
                        self.state = State::CsiParam;
                    }
                    64..=126 => {
                        self.state = State::Ground;
                        self.csi(c as u8);
                        self.join = 0;
                    }
                    _ => self.state = State::CsiIgnore,
                }
                return;
            }
            State::CsiIgnore => {
                if (64..127).contains(&c) {
                    self.state = State::Ground;
                }
                return;
            }
        }
        self.join = 0;
    }

    fn clear(&mut self) {
        self.n = 1;
        self.params[0] = 0;
        self.private = false;
    }

    fn enter_escape(&mut self) {
        self.clear();
        self.state = State::Escape;
    }

    // UTF-8 decoding, split anywhere
    fn write(&mut self, data: &[u8]) {
        let mut i = 0;
        while i < data.len() {
            let b = data[i];
            if self.need == 0 {
                i += 1;
                if b < 128 {
                    if (32..127).contains(&b) && !self.tail_on && self.state == State::Ground {
                        self.print(b as u32);
                    } else {
                        self.feed(b as u32);
                    }
                } else if (194..=223).contains(&b) {
                    (self.need, self.acc, self.lo, self.hi) = (1, b as u32 - 192, 128, 191);
                } else if (224..=239).contains(&b) {
                    let lo = if b == 224 { 160 } else { 128 };
                    let hi = if b == 237 { 159 } else { 191 };
                    (self.need, self.acc, self.lo, self.hi) = (2, b as u32 - 224, lo, hi);
                } else if (240..=244).contains(&b) {
                    let lo = if b == 240 { 144 } else { 128 };
                    let hi = if b == 244 { 143 } else { 191 };
                    (self.need, self.acc, self.lo, self.hi) = (3, b as u32 - 240, lo, hi);
                } else {
                    self.feed(65533);
                }
            } else if b >= self.lo && b <= self.hi {
                i += 1;
                self.acc = self.acc * 64 + b as u32 - 128;
                self.lo = 128;
                self.hi = 191;
                self.need -= 1;
                if self.need == 0 && self.acc != 65279 {
                    self.feed(self.acc);
                }
            } else {
                self.need = 0;
                self.feed(65533);
            }
        }
    }

    // Rows stay, the width changes; the normal screen reflows.
    fn set_cols(&mut self, cols: usize) {
        if cols == self.cols {
            return;
        }
        let alt = self.alt;
        resize(&mut self.act, cols, !alt);
        resize(&mut self.other, cols, alt);
        self.cols = cols;
    }
}

fn restride(b: &mut Buf, cols: usize) {
    for line in &mut b.lines {
        line.cells.resize(cols, Cell { content: NULL, fg: 0, bg: 0 });
    }
    b.cols = cols;
}

fn resize(b: &mut Buf, cols: usize, scrollback: bool) {
    let old = b.cols;
    if b.lines.is_empty() {
        b.x = b.x.min(cols.min(old) - 1);
        b.cols = cols;
        b.top = 0;
        b.bot = b.rows - 1;
        return;
    }
    if cols > old {
        restride(b, cols);
    }
    b.x = b.x.min(cols - 1);
    b.y = b.y.min(b.rows - 1);
    b.top = 0;
    b.bot = b.rows - 1;
    if cols < old {
        if scrollback {
            reflow_smaller(b, cols);
        } else {
            restride(b, cols);
        }
    } else if cols > old && scrollback {
        reflow_larger(b, old);
    }
}

fn run_end(b: &Buf, i: usize) -> usize {
    let mut e = i + 1;
    while e < b.lines.len() && b.lines[e].wrapped {
        e += 1;
    }
    e
}

// The cells line i gives to its logical line, whose last line is `last`.
fn wrapped_len(b: &Buf, i: usize, last: usize, old: usize) -> usize {
    let line = &b.lines[i];
    if i == last {
        return line.trimmed_len();
    }
    if !line.cells[old - 1].has_content() && line.cells[old - 1].width() == 1 && b.lines[i + 1].cells[0].width() == 2 {
        return old - 1;
    }
    old
}

// Copies n cells from column sx of line s to column dx of line d.
fn move_cells(b: &mut Buf, s: usize, sx: usize, d: usize, dx: usize, n: usize) {
    if s == d {
        b.lines[s].cells.copy_within(sx..sx + n, dx);
        return;
    }
    let from = std::mem::take(&mut b.lines[s].cells);
    b.lines[d].cells[dx..dx + n].copy_from_slice(&from[sx..sx + n]);
    b.lines[s].cells = from;
}

// Wider: moves the text of the wrapped lines [start, start + n) as far up as it goes.
fn join_group(b: &mut Buf, start: usize, n: usize, old: usize) -> usize {
    let cols = b.cols;
    let last = start + n - 1;
    let mut dest = 0;
    let mut dest_col = wrapped_len(b, start, last, old).min(cols - 1);
    let mut src = 1;
    let mut src_col = 0;
    while src < n && dest < n {
        let src_len = wrapped_len(b, start + src, last, old).min(cols);
        let cnt = src_len.saturating_sub(src_col).min(cols - dest_col);
        move_cells(b, start + src, src_col, start + dest, dest_col, cnt);
        dest_col += cnt;
        if dest_col == cols {
            dest += 1;
            dest_col = 0;
        }
        src_col += cnt;
        if src_col >= src_len {
            src += 1;
            src_col = 0;
        }
        if dest_col == 0 && dest != 0 && b.lines[start + dest - 1].cells[cols - 1].width() == 2 {
            move_cells(b, start + dest - 1, cols - 1, start + dest, 0, 1);
            dest_col = 1;
            b.lines[start + dest - 1].cells[cols - 1] = Cell { content: NULL, fg: 0, bg: 0 };
        }
    }
    if dest < n {
        b.lines[start + dest].replace(dest_col, cols, 0, 0);
    }
    dest
}

fn reflow_larger(b: &mut Buf, old: usize) {
    let total = b.lines.len();
    let abs = b.ybase + b.y;
    let mut gone = vec![false; total];
    let mut removed = 0;
    let mut y = 0;
    while y + 1 < total {
        let end = run_end(b, y);
        let n = end - y;
        if n >= 2 && !(abs >= y && abs < end) {
            let dest = join_group(b, y, n, old);
            let mut k = n - 1;
            while k > 0 && (k > dest || b.lines[y + k].trimmed_len() == 0) {
                gone[y + k] = true;
                removed += 1;
                k -= 1;
            }
        }
        y = end;
    }
    if removed == 0 {
        return;
    }
    let mut i = 0;
    b.lines.retain(|_| {
        i += 1;
        !gone[i - 1]
    });
    for _ in 0..removed {
        if b.ybase == 0 {
            b.y = b.y.saturating_sub(1);
            if b.lines.len() < b.rows {
                b.push_line(0, 0, false);
            }
        } else {
            b.ybase -= 1;
        }
    }
    b.saved_y = b.saved_y.saturating_sub(removed);
}

// Where the reading of the old lines of one logical line has got to.
#[derive(Clone, Copy, Default)]
struct Cut {
    len: usize,
    src_col: usize,
    src_line: usize,
    avail: usize,
}

fn needed_cells(b: &Buf, start: usize, n: usize, old: usize) -> usize {
    (0..n).map(|k| wrapped_len(b, start + k, start + n - 1, old)).sum()
}

fn next_cut(b: &Buf, start: usize, n: usize, cols: usize, needed: usize, c: Cut) -> Cut {
    if needed - c.avail < cols {
        return Cut { len: needed - c.avail, avail: needed, ..c };
    }
    let mut sc = c.src_col + cols;
    let mut sl = c.src_line;
    let t = wrapped_len(b, start + sl, start + n - 1, b.cols);
    if sc > t {
        sc -= t;
        sl += 1;
    }
    let wide = b.lines[start + sl].cells[sc - 1].width() == 2;
    if wide {
        sc -= 1;
    }
    let len = if wide { cols - 1 } else { cols };
    Cut { len, src_col: sc, src_line: sl, avail: c.avail + len }
}

fn count_cuts(b: &Buf, start: usize, n: usize, cols: usize) -> usize {
    let needed = needed_cells(b, start, n, b.cols);
    let mut c = Cut::default();
    let mut m = 0;
    while c.avail < needed {
        c = next_cut(b, start, n, cols, needed, c);
        m += 1;
    }
    m
}

// Bottom up: marks the first line of every logical line that is cut again and moves the cursor and the screen as
// xterm does. Returns the lines popped from the end.
fn plan_smaller(b: &mut Buf, cols: usize, marks: &mut [bool]) -> usize {
    let total = b.lines.len();
    let rows = b.rows;
    let max_len = b.cap;
    let mut shown = total;
    let mut added = 0;
    let mut yy = total;
    while yy > 0 {
        let at = yy - 1;
        if !b.lines[at].wrapped && b.lines[at].trimmed_len() <= cols {
            yy -= 1;
            continue;
        }
        let mut start = at;
        while start > 0 && b.lines[start].wrapped {
            start -= 1;
        }
        let n = at - start + 1;
        let abs = b.ybase + b.y;
        if !(abs >= start && abs < start + n) {
            let m = count_cuts(b, start, n, cols);
            let add = m as i64 - n as i64;
            let trimmed = if b.ybase == 0 && b.y != shown - 1 {
                (b.y as i64 - max_len as i64 + add).max(0)
            } else {
                (shown as i64 - max_len as i64 + add).max(0)
            };
            if add > 0 {
                added += add as usize;
            }
            marks[start] = true;
            for _ in 0..(add - trimmed).max(0) {
                if b.ybase == 0 {
                    if b.y < rows - 1 {
                        b.y += 1;
                        shown = shown.saturating_sub(1);
                    } else {
                        b.ybase += 1;
                    }
                } else if b.ybase < max_len.min(shown + added) - rows {
                    b.ybase += 1;
                }
            }
            b.saved_y = (b.saved_y as i64 + add).min((b.ybase + rows - 1) as i64).max(0) as usize;
        }
        yy = start;
    }
    total - shown
}

fn append_line(b: &Buf, i: usize, d: &mut Buf) {
    let src = &b.lines[i];
    d.push_line(0, 0, src.wrapped);
    let dst = d.lines.back_mut().unwrap();
    let n = d.cols.min(b.cols);
    dst.cells[..n].copy_from_slice(&src.cells[..n]);
}

// The logical line [start, start + n) of b, cut at the width of d. Lines of b from `keep` on were popped.
fn emit_group(b: &Buf, d: &mut Buf, start: usize, n: usize, keep: usize) {
    let cols = d.cols;
    let old = b.cols;
    let needed = needed_cells(b, start, n, old);
    let mut cut = Cut::default();
    let mut s = 0;
    let mut c = 0;
    let mut t = wrapped_len(b, start, start + n - 1, old);
    let mut k = 0;
    while k < n || cut.avail < needed {
        let mut want = 0;
        if cut.avail < needed {
            cut = next_cut(b, start, n, cols, needed, cut);
            want = cut.len;
        }
        let show = k >= n || start + k < keep;
        if show {
            if k < n {
                append_line(b, start + k, d);
            } else {
                d.push_line(0, 0, true);
            }
        }
        let mut filled = 0;
        while filled < want && s < n {
            if c >= t {
                s += 1;
                c = 0;
                if s < n {
                    t = wrapped_len(b, start + s, start + n - 1, old);
                }
            } else {
                let take = (t - c).min(want - filled);
                if show {
                    let dst = d.lines.back_mut().unwrap();
                    dst.cells[filled..filled + take].copy_from_slice(&b.lines[start + s].cells[c..c + take]);
                }
                c += take;
                filled += take;
            }
        }
        if show && want > 0 && want < cols {
            d.lines.back_mut().unwrap().cells[want] = Cell { content: NULL, fg: 0, bg: 0 };
        }
        k += 1;
    }
}

fn reflow_smaller(b: &mut Buf, cols: usize) {
    let total = b.lines.len();
    let mut marks = vec![false; total];
    let pops = plan_smaller(b, cols, &mut marks);
    let mut d = Buf::new(cols, b.rows, b.cap);
    let keep = total - pops;
    let mut i = 0;
    while i < total {
        if marks[i] {
            let end = run_end(b, i);
            emit_group(b, &mut d, i, end - i, keep);
            i = end;
        } else {
            if i < keep {
                append_line(b, i, &mut d);
            }
            i += 1;
        }
    }
    b.lines = d.lines;
    b.cols = cols;
}

// ---------------------------------------------------------------- snapshot

#[derive(Default)]
struct Walk {
    nulls: usize,
    fg: u32,
    bg: u32,
    style_line: usize,
    style_col: usize,
    back_bg: u32,
    row: usize,
    col: usize,
    content_row: usize,
    content_col: usize,
    mark: usize,
}

fn color_key(v: u32) -> u32 {
    let mode = v & CM;
    if mode == 0 {
        0
    } else if mode == CM {
        v & COLOR
    } else {
        mode | (v & 255)
    }
}

fn flag_bits(fg: u32, bg: u32) -> u32 {
    let mut f = 0;
    if fg & INVERSE != 0 {
        f |= 1;
    }
    if fg & BOLD != 0 {
        f |= 2;
    }
    if fg & UNDERLINE != 0 || bg & EXTENDED != 0 {
        f |= 4;
    }
    if bg & OVERLINE != 0 {
        f |= 8;
    }
    if fg & BLINK != 0 {
        f |= 16;
    }
    if fg & INVISIBLE != 0 {
        f |= 32;
    }
    if bg & ITALIC != 0 {
        f |= 64;
    }
    if bg & DIM != 0 {
        f |= 128;
    }
    if fg & STRIKE != 0 {
        f |= 256;
    }
    if fg & UNDERLINE != 0 && bg & EXTENDED == 0 {
        f |= 512;
    }
    f
}

fn style_differs(fg: u32, bg: u32, old_fg: u32, old_bg: u32) -> bool {
    color_key(fg) != color_key(old_fg) || color_key(bg) != color_key(old_bg) || flag_bits(fg, bg) != flag_bits(old_fg, old_bg)
}

fn num(out: &mut Vec<u8>, v: u64) {
    let mut digits = [0u8; 20];
    let mut i = 19;
    let mut x = v;
    digits[i] = b'0' + (x % 10) as u8;
    x /= 10;
    while x > 0 {
        i -= 1;
        digits[i] = b'0' + (x % 10) as u8;
        x /= 10;
    }
    out.extend_from_slice(&digits[i..]);
}

fn param(out: &mut Vec<u8>, first: bool, v: u32) {
    if !first {
        out.push(b';');
    }
    num(out, v as u64);
}

fn color_params(out: &mut Vec<u8>, first: bool, key: u32, base: u32) {
    let mode = key & CM;
    if mode == CM {
        param(out, first, base + 8);
        param(out, false, 2);
        param(out, false, key >> 16 & 255);
        param(out, false, key >> 8 & 255);
        param(out, false, key & 255);
    } else if mode != 0 {
        let c = key & 255;
        if c >= 16 {
            param(out, first, base + 8);
            param(out, false, 5);
            param(out, false, c);
        } else if c >= 8 {
            param(out, first, base + 60 + c - 8);
        } else {
            param(out, first, base + c);
        }
    } else {
        param(out, first, base + 9);
    }
}

fn sgr_diff(out: &mut Vec<u8>, fg: u32, bg: u32, old_fg: u32, old_bg: u32) {
    const CODES: [(u32, u32); 9] =
        [(7, 27), (1, 22), (4, 24), (53, 55), (5, 25), (8, 28), (3, 23), (2, 22), (9, 29)];
    if !style_differs(fg, bg, old_fg, old_bg) {
        return;
    }
    out.extend_from_slice(b"\x1b[");
    if fg == 0 && bg == 0 {
        if old_fg != 0 || old_bg != 0 {
            out.push(b'0');
        }
    } else {
        let mut first = true;
        let key_fg = color_key(fg);
        if key_fg != color_key(old_fg) {
            color_params(out, first, key_fg, 30);
            first = false;
        }
        let key_bg = color_key(bg);
        if key_bg != color_key(old_bg) {
            color_params(out, first, key_bg, 40);
            first = false;
        }
        let now = flag_bits(fg, bg);
        let before = flag_bits(old_fg, old_bg);
        for (i, &(set, unset)) in CODES.iter().enumerate() {
            let on = now >> i & 1 != 0;
            if on != (before >> i & 1 != 0) || (i == 2 && (now & 512) != (before & 512)) {
                param(out, first, if on { set } else { unset });
                first = false;
            }
        }
    }
    out.push(b'm');
}

fn csi_n(out: &mut Vec<u8>, n: usize, last: u8) {
    out.extend_from_slice(b"\x1b[");
    num(out, n as u64);
    out.push(last);
}

impl Walk {
    fn flush(&mut self, out: &mut Vec<u8>) {
        if self.nulls == 0 {
            return;
        }
        if color_key(self.bg) != color_key(self.back_bg) {
            csi_n(out, self.nulls, b'X');
        }
        csi_n(out, self.nulls, b'C');
        self.nulls = 0;
    }

    fn cell(&mut self, out: &mut Vec<u8>, pool: &[u8], c: Cell, line: usize, x: usize) {
        let width = c.width();
        if width == 0 || width > 2 {
            return;
        }
        let empty = !c.has_content();
        let changed = if empty { color_key(self.bg) != color_key(c.bg) } else { style_differs(c.fg, c.bg, self.fg, self.bg) };
        if changed {
            self.flush(out);
            (self.row, self.col, self.content_row, self.content_col) = (line, x, line, x);
            sgr_diff(out, c.fg, c.bg, self.fg, self.bg);
            (self.fg, self.bg, self.style_line, self.style_col) = (c.fg, c.bg, line, x);
        }
        if empty {
            self.nulls = (self.nulls + width).min(4000);
        } else {
            self.flush(out);
            put_text(out, pool, c.content);
            (self.row, self.col, self.content_row, self.content_col) = (line, x + width, line, x + width);
        }
    }

    // brings the reader past the last column of the alternate screen's row `line`
    fn print_last(&mut self, out: &mut Vec<u8>, b: &Buf, line: usize) -> bool {
        let cells = &b.lines[line].cells;
        let mut x = b.cols - 1;
        if cells[x].width() == 0 {
            x -= 1;
        }
        let c = cells[x];
        if !c.has_content() || c.width() != b.cols - x {
            return false;
        }
        out.extend_from_slice(b"\x1b[");
        num(out, line as u64 + 1);
        out.push(b';');
        num(out, x as u64 + 1);
        out.extend_from_slice(b"H\x1b[0m");
        sgr_diff(out, c.fg, c.bg, 0, 0);
        put_text(out, &b.pool, c.content);
        (self.fg, self.bg) = (c.fg, c.bg);
        true
    }

    // what joins a row to a soft-wrapped next one
    fn wrap_joint(&mut self, out: &mut Vec<u8>, b: &Buf, line: usize, keep: bool) {
        let cols = b.cols;
        let here = &b.lines[line].cells;
        let next = &b.lines[line + 1].cells;
        let (last, second, first) = (here[cols - 1], here[cols - 2], next[0]);
        let wide = first.width() > 1;
        let room = if first.has_content() && wide { self.nulls <= 1 } else { self.nulls == 0 };
        let mut valid = false;
        if room && (first.has_content() || !keep) {
            let first_bg = color_key(first.bg);
            let last_bg = color_key(last.bg);
            if (last.has_content() || last.width() == 0) && last_bg == first_bg {
                valid = true;
            }
            if wide && (second.has_content() || second.width() == 0) && last_bg == first_bg && color_key(second.bg) == first_bg {
                valid = true;
            }
        }
        if valid {
            return;
        }
        if keep && !first.has_content() && self.nulls == 0 && !self.print_last(out, b, line) {
            csi_n(out, line + 2, b'H');
            (self.row, self.col) = (line + 1, 0);
            return;
        }
        for _ in 0..self.nulls + 1 {
            out.push(b'-');
        }
        csi_n(out, 1, b'D');
        csi_n(out, 1, b'X');
        if self.nulls > 0 {
            let skip = cols.saturating_sub(self.nulls);
            out.extend_from_slice(b"\x1b[A");
            if skip > 0 {
                csi_n(out, skip, b'C');
            }
            csi_n(out, self.nulls, b'X');
            if skip > 0 {
                csi_n(out, skip, b'D');
            }
            out.extend_from_slice(b"\x1b[B");
        }
        if keep && !first.has_content() && color_key(first.bg) != color_key(self.bg) {
            sgr_diff(out, first.fg, first.bg, self.fg, self.bg);
            csi_n(out, 1, b'X');
            (self.fg, self.bg) = (first.fg, first.bg);
        }
        (self.row, self.col, self.content_row, self.content_col) = (line + 1, 0, line + 1, 0);
    }
}

// The characters of a cell with content.
fn put_text(out: &mut Vec<u8>, pool: &[u8], content: u32) {
    let cp = content % UNIT;
    if cp < 128 {
        out.push(cp as u8);
    } else if cp < COMBINED {
        let mut utf8 = [0u8; 4];
        out.extend_from_slice(char::from_u32(cp).unwrap_or('\u{fffd}').encode_utf8(&mut utf8).as_bytes());
    } else {
        let at = (cp - COMBINED) as usize;
        for code in pool[at + 1..at + 1 + 3 * pool[at] as usize].chunks_exact(3) {
            let cp = u32::from_le_bytes([code[0], code[1], code[2], 0]);
            let mut utf8 = [0u8; 4];
            out.extend_from_slice(char::from_u32(cp).unwrap_or('\u{fffd}').encode_utf8(&mut utf8).as_bytes());
        }
    }
}

fn relative(out: &mut Vec<u8>, delta: i64, forward: u8, back: u8) {
    if delta > 0 {
        csi_n(out, delta as usize, forward);
    } else if delta < 0 {
        csi_n(out, (-delta) as usize, back);
    }
}

fn lines(out: &mut Vec<u8>, b: &Buf, start: usize, limit: usize, fg: u32, bg: u32, keep: bool) -> bool {
    let end = b.lines.len();
    if out.len() > limit {
        return false;
    }
    let mut w = Walk { row: start, content_row: start, mark: out.len(), ..Walk::default() };
    for line in start..end {
        for (x, &c) in b.lines[line].cells.iter().enumerate() {
            w.cell(out, &b.pool, c, line, x);
            if out.len() > limit {
                return false;
            }
        }
        if w.nulls > 0 && color_key(w.bg) != color_key(w.back_bg) {
            csi_n(out, w.nulls, b'X');
            if keep {
                (w.content_row, w.content_col) = (line, w.col);
            }
        }
        if w.content_row >= line {
            w.mark = out.len();
        }
        if line + 1 < end {
            if line - start >= b.rows && w.style_line < end && w.style_col < b.cols {
                w.back_bg = b.lines[w.style_line].cells[w.style_col].bg;
            }
            if b.lines[line + 1].wrapped {
                w.wrap_joint(out, b, line, keep);
            } else {
                out.extend_from_slice(b"\r\n");
                (w.row, w.col) = (line + 1, 0);
            }
        }
        w.nulls = 0;
        if out.len() > limit {
            return false;
        }
    }
    let (mut row, mut col) = (w.row, w.col);
    if end - start <= b.rows {
        out.truncate(w.mark);
        (row, col) = (w.content_row, w.content_col);
    }
    let down = (b.ybase + b.y) as i64 - row as i64;
    let right = b.x as i64 - col as i64;
    let there = keep && b.x == b.cols && (down != 0 || right != 0) && out.len() <= limit && w.print_last(out, b, b.ybase + b.y);
    if !there {
        relative(out, down, b'B', b'A');
        relative(out, right, b'C', b'D');
    }
    sgr_diff(out, fg, bg, w.fg, w.bg);
    out.len() <= limit
}

impl Terminal {
    fn serialize(&self, cap: usize, out: &mut Vec<u8>) -> usize {
        let limit = cap - 4;
        let history = if self.alt { &self.other } else { &self.act }.lines.len().saturating_sub(self.rows);
        out.clear();
        if self.alt {
            let start = self.other.lines.len() - (history + self.rows).min(self.other.lines.len());
            let (fg, bg) = (self.other.saved_fg, self.other.saved_bg & !EXTENDED);
            assert!(lines(out, &self.other, start, limit, fg, bg, false));
            out.extend_from_slice(b"\x1b[?1049h");
            sgr_diff(out, 0, 0, fg, bg);
            if color_key(bg) != 0 {
                out.extend_from_slice(b"\x1b[2J");
            }
            out.extend_from_slice(b"\x1b[H");
            assert!(lines(out, &self.act, 0, limit, self.pen.fg, self.pen.bg, true));
        } else {
            let start = self.act.lines.len() - (history + self.rows).min(self.act.lines.len());
            assert!(lines(out, &self.act, start, limit, self.pen.fg, self.pen.bg, false));
        }
        if self.act.top != 0 || self.act.bot != self.rows - 1 {
            out.extend_from_slice(b"\x1b[");
            num(out, self.act.top as u64 + 1);
            out.push(b';');
            num(out, self.act.bot as u64 + 1);
            out.push(b'r');
            out.extend_from_slice(b"\x1b[");
            num(out, self.act.y as u64 + 1);
            out.push(b';');
            num(out, self.act.x as u64 + 1);
            out.push(b'H');
        }
        if self.cursor_hidden {
            out.extend_from_slice(b"\x1b[?25l");
        }
        assert!(out.len() <= limit);
        out.extend_from_slice(b"\x1b[0m");
        history
    }
}

#[allow(clippy::too_many_arguments)]
fn hold(data: &[u8], cols: usize, rows: usize, other_cols: usize, resizes: usize, snapshots: usize, sessions: usize,
    out: &mut Vec<u8>) -> i64 {
    let mut t = Terminal::new(cols, rows);
    t.write(data);
    for i in 0..resizes {
        t.set_cols(if i % 2 == 0 { other_cols } else { cols });
    }
    let mut sum = 0i64;
    for _ in 0..snapshots {
        let used = t.serialize(16777216, out);
        sum = sum.wrapping_add((used + out.len()) as i64);
    }
    if sessions > 1 {
        sum = sum.wrapping_add(hold(data, cols, rows, other_cols, resizes, snapshots, sessions - 1, out));
    }
    sum.wrapping_add((t.act.x * 1000 + t.act.y) as i64)
}

pub fn work(data: &[u8], cols: i64, rows: i64, other_cols: i64, resizes: i64, snapshots: i64, sessions: i64) -> Vec<u8> {
    let mut out = Vec::new();
    let sum = hold(data, cols as usize, rows as usize, other_cols as usize, resizes as usize, snapshots as usize,
        sessions as usize, &mut out);
    out.extend_from_slice(&(sum as u32).to_le_bytes());
    out
}

// Combining characters, insert mode and DEC charsets: pkgs/vt tests for them on every printed character, so this side
// does too. The benchmark data never takes these paths; the bodies are only as long as needed to keep the branches.
#[cold]
fn translate(_set: u32, cp: u32) -> u32 {
    cp + 0x2400
}

// An entry is a count and that many code points of 3 bytes; a longer one is written again at the end, as the old one
// may be shared by another cell after a reflow.
fn combine(pool: &mut Vec<u8>, cell: &mut Cell, width: u32, cp: u32) {
    let low = cell.content % UNIT;
    let start = pool.len();
    let mut text = low;
    if low >= COMBINED {
        let at = (low - COMBINED) as usize;
        let n = pool[at];
        if n < 32 {
            pool.push(n + 1);
            pool.extend_from_within(at + 1..at + 1 + 3 * n as usize);
            pool.extend_from_slice(&cp.to_le_bytes()[..3]);
            text = COMBINED + start as u32;
        }
    } else if low != 0 {
        pool.push(2);
        pool.extend_from_slice(&low.to_le_bytes()[..3]);
        pool.extend_from_slice(&cp.to_le_bytes()[..3]);
        text = COMBINED + start as u32;
    } else {
        text = cp;
    }
    cell.content = width * UNIT + text;
}

// Keeps only the entries cells of the buffer still point at.
#[cold]
fn compact(b: &mut Buf) {
    let pool = std::mem::take(&mut b.pool);
    let mut kept = Vec::new();
    for line in b.lines.iter_mut().rev() {
        for cell in &mut line.cells {
            let low = cell.content % UNIT;
            if low < COMBINED {
                continue;
            }
            let at = (low - COMBINED) as usize;
            let size = 1 + 3 * pool[at] as usize;
            if size <= KEEP - kept.len() {
                cell.content = cell.content - low + COMBINED + kept.len() as u32;
                kept.extend_from_slice(&pool[at..at + size]);
            } else {
                cell.content = cell.content - low + u32::from_le_bytes([pool[at + 1], pool[at + 2], pool[at + 3], 0]);
            }
        }
    }
    b.pool_limit = (2 * kept.len()).clamp(POOL_FIRST, POOL_MAX);
    b.pool = kept;
}
