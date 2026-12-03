//! Layout: plain f64 boxes, splits and hit testing. No crate types (UI_SPEC section 1: core layer).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w: w.max(0.0), h: h.max(0.0) }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }

    /// Shrink by `d` on every side, never below zero size.
    pub fn inset(&self, d: f64) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }
}

/// Split off a fixed-width column on the left. The fixed part is clamped to the parent width, so the two parts
/// always sum to the parent (section 4: layout size sums).
pub fn split_left(r: Rect, w: f64) -> (Rect, Rect) {
    let w = w.clamp(0.0, r.w);
    (Rect::new(r.x, r.y, w, r.h), Rect::new(r.x + w, r.y, r.w - w, r.h))
}

/// Split off a fixed-width column on the right.
pub fn split_right(r: Rect, w: f64) -> (Rect, Rect) {
    let w = w.clamp(0.0, r.w);
    (Rect::new(r.x, r.y, r.w - w, r.h), Rect::new(r.x + r.w - w, r.y, w, r.h))
}

/// Split off a fixed-height row at the bottom.
pub fn split_bottom(r: Rect, h: f64) -> (Rect, Rect) {
    let h = h.clamp(0.0, r.h);
    (Rect::new(r.x, r.y, r.w, r.h - h), Rect::new(r.x, r.y + r.h - h, r.w, h))
}

/// Split vertically by a ratio in [0, 1] with a minimum size for both parts (section 4: split ratios).
pub fn split_ratio_v(r: Rect, ratio: f64, min: f64) -> (Rect, Rect) {
    let ratio = ratio.clamp(0.0, 1.0);
    let min = min.min(r.h / 2.0);
    let top = (r.h * ratio).clamp(min, r.h - min);
    (Rect::new(r.x, r.y, r.w, top), Rect::new(r.x, r.y + top, r.w, r.h - top))
}

/// Visible index range of a list with per-row heights, given a scroll offset and a viewport height.
/// Returns (first, last_exclusive, y of first row relative to the list top before scrolling).
/// `first <= last <= heights.len()` always holds (section 4: list indices).
pub fn visible_range(heights: &[f64], gap: f64, scroll: f64, view_h: f64) -> (usize, usize, f64) {
    let mut y = 0.0;
    let mut first = heights.len();
    let mut first_y = 0.0;
    for (i, h) in heights.iter().enumerate() {
        if y + h > scroll {
            first = i;
            first_y = y;
            break;
        }
        y += h + gap;
    }
    let mut last = first;
    let mut yy = first_y;
    while last < heights.len() && yy < scroll + view_h {
        yy += heights[last] + gap;
        last += 1;
    }
    (first, last, first_y)
}

pub fn total_height(heights: &[f64], gap: f64) -> f64 {
    let n = heights.len();
    if n == 0 {
        return 0.0;
    }
    heights.iter().sum::<f64>() + gap * (n - 1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sum_to_parent() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        let (a, b) = split_left(r, 140.0);
        assert_eq!(a.w + b.w, 100.0);
        assert_eq!(b.w, 0.0);
        let (t, btm) = split_ratio_v(r, 0.9, 20.0);
        assert_eq!(t.h + btm.h, 50.0);
        assert!(btm.h >= 20.0);
    }

    #[test]
    fn visible_range_basic() {
        let hs = vec![10.0; 100];
        let (f, l, fy) = visible_range(&hs, 0.0, 25.0, 30.0);
        assert_eq!((f, fy), (2, 20.0));
        assert_eq!(l, 6);
        let (f, l, _) = visible_range(&hs, 0.0, 5000.0, 30.0);
        assert_eq!((f, l), (100, 100));
        assert_eq!(total_height(&hs, 2.0), 1000.0 + 198.0);
    }
}
