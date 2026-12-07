#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// securityOrigin is an http(s) origin
    Security,
    /// securityOrigin is set but not http(s): opaque
    Opaque,
    /// empty securityOrigin and an about:blank / about:srcdoc url
    Inherit,
    /// empty securityOrigin and a url that parses to an http(s) origin
    Url,
    /// anything else
    Unparsed,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameFacts {
    pub parent: Option<u32>,
    pub source: Source,
}

pub fn frame_key(target_gen: u32, frame_doc: u32) -> u64 {
    target_gen as u64 * (1 << 32) + frame_doc as u64
}

/// Index of the frame whose own origin text is this frame's origin, or None.
/// The walk over parents is bounded by the frame count (a cycle gives None).
pub fn origin_index(frames: &[FrameFacts], start: u32) -> Option<usize> {
    let mut at = start as usize;
    if at >= frames.len() {
        return None;
    }
    for _ in 0..frames.len() {
        let f = frames[at];
        match f.source {
            Source::Security => return Some(at),
            Source::Opaque => return None,
            Source::Inherit => {
                let parent = f.parent? as usize;
                if parent >= frames.len() {
                    return None;
                }
                at = parent;
            }
            Source::Url => return Some(at),
            Source::Unparsed => return None,
        }
    }
    None
}

/// Is `target` the `root` frame or below it? Walks parents from target, bounded by the frame count.
pub fn contains(frames: &[FrameFacts], root: u32, target: u32) -> bool {
    if root as usize >= frames.len() || target as usize >= frames.len() {
        return false;
    }
    let mut at = target as usize;
    for _ in 0..frames.len() {
        if at == root as usize {
            return true;
        }
        let Some(parent) = frames[at].parent else {
            return false;
        };
        let parent = parent as usize;
        if parent >= frames.len() {
            return false;
        }
        at = parent;
    }
    false
}

#[derive(Clone, Copy)]
pub struct Quad {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub x3: f64,
    pub y3: f64,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
pub enum AxisRect {
    Empty,
    Rect(Rect),
    Tilted,
}

fn gap(a: f64, b: f64) -> f64 {
    if a > b {
        return a - b;
    }
    b - a
}

fn finite(q: Quad) -> bool {
    q.x0.is_finite()
        && q.y0.is_finite()
        && q.x1.is_finite()
        && q.y1.is_finite()
        && q.x2.is_finite()
        && q.y2.is_finite()
        && q.x3.is_finite()
        && q.y3.is_finite()
}

pub fn axis_rect(q: Quad) -> AxisRect {
    if !finite(q) {
        return AxisRect::Empty;
    }
    let flat = gap(q.y0, q.y1) <= 0.5
        && gap(q.y2, q.y3) <= 0.5
        && gap(q.x0, q.x3) <= 0.5
        && gap(q.x1, q.x2) <= 0.5;
    if !flat {
        return AxisRect::Tilted;
    }
    let width = q.x1 - q.x0;
    let height = q.y3 - q.y0;
    if width < -0.5 || height < -0.5 {
        return AxisRect::Tilted;
    }
    if width <= 0.0 || height <= 0.0 {
        return AxisRect::Empty;
    }
    AxisRect::Rect(Rect { left: q.x0, top: q.y0, width, height })
}
