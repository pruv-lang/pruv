#[derive(Clone, Copy)]
pub struct Bounds {
    pub start: i64,
    pub end: i64,
}

pub enum Range {
    Full,
    Bad,
    Partial(Bounds),
}

pub enum Handle {
    Close,
    FullStream,
    BoundedStream,
}

pub struct Decision {
    pub status: i64,
    pub content_type: bool,
    pub accept_ranges: bool,
    pub content_length: bool,
    pub content_range: bool,
    pub length: i64,
    pub bounds: Option<Bounds>,
    pub handle: Handle,
}

const LIMIT: i64 = 9_007_199_254_740_992;

fn ascii_space(byte: u8) -> bool {
    (9..=13).contains(&byte) || byte == b' '
}

// Headers.get returns a ByteString. Of the non-ASCII JS trim characters,
// only NBSP can reach this cut; it is encoded as C2 A0 in the Rust str.
fn trim_bounds(s: &[u8]) -> (usize, usize) {
    let mut left = 0;
    let mut right = s.len();
    while left < right {
        if ascii_space(s[left]) {
            left += 1;
        } else if right - left >= 2 && s[left] == 194 && s[left + 1] == 160 {
            left += 2;
        } else {
            break;
        }
    }
    while left < right {
        if ascii_space(s[right - 1]) {
            right -= 1;
        } else if right - left >= 2 && s[right - 2] == 194 && s[right - 1] == 160 {
            right -= 2;
        } else {
            break;
        }
    }
    (left, right)
}

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

fn decimal(s: &[u8], mut at: usize, end: usize) -> (usize, i64) {
    let mut value = 0;
    while at < end && is_digit(s[at]) {
        value = (value * 10 + i64::from(s[at] - b'0')).min(LIMIT);
        at += 1;
    }
    (at, value)
}

pub fn byte_range(header: &str, present: bool, size: i64) -> Range {
    if !present || header.is_empty() {
        return Range::Full;
    }
    let s = header.as_bytes();
    let (left, right) = trim_bounds(s);
    if right - left < 7 || s[left] != b'b' || s[left + 1] != b'y'
        || s[left + 2] != b't' || s[left + 3] != b'e' || s[left + 4] != b's'
        || s[left + 5] != b'='
    {
        return Range::Full;
    }
    let first = left + 6;
    let (dash, a) = decimal(s, first, right);
    if dash == right || s[dash] != b'-' {
        return Range::Full;
    }
    let second = dash + 1;
    let (stop, b) = decimal(s, second, right);
    if stop != right || (dash == first && stop == second) {
        return Range::Full;
    }
    let start = if dash != first { a } else { (size - b).max(0) };
    let end = if dash != first && stop != second { b.min(size - 1) } else { size - 1 };
    if start <= end && start < size {
        Range::Partial(Bounds { start, end })
    } else {
        Range::Bad
    }
}

#[inline(never)]
pub fn serve_byte_range(header: &str, present: bool, size: i64, head: bool) -> Decision {
    let (status, length, bounds, stream) = match byte_range(header, present, size) {
        Range::Bad => return Decision {
            status: 416,
            content_type: false,
            accept_ranges: false,
            content_length: false,
            content_range: true,
            length: 0,
            bounds: None,
            handle: Handle::Close,
        },
        Range::Full => (200, size, None, Handle::FullStream),
        Range::Partial(bounds) => (206, bounds.end - bounds.start + 1, Some(bounds), Handle::BoundedStream),
    };
    Decision {
        status,
        content_type: true,
        accept_ranges: true,
        content_length: true,
        content_range: status == 206,
        length,
        bounds,
        handle: if head || size == 0 { Handle::Close } else { stream },
    }
}
