pub enum Verdict {
    Release,
    Snap(f64),
    Ease(f64),
}

pub fn scroll_verdict(top: f64, last: f64, height: f64, client: f64) -> Verdict {
    if top < last - 1.0 {
        return Verdict::Release;
    }
    let gap = height - client - top;
    if gap < 1.0 {
        return Verdict::Snap(height);
    }
    Verdict::Ease(top + (gap * 0.18).max(1.0))
}
