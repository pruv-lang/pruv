#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSize {
    pub width: i64,
    pub height: i64,
}

pub fn frame_size(width: i64, height: i64, max_width: i64, max_height: i64) -> FrameSize {
    let sw = (width as f64).max(2.0);
    let sh = (height as f64).max(2.0);
    let scale = 1.0_f64.min(max_width as f64 / sw).min(max_height as f64 / sh);
    FrameSize {
        width: ((sw * scale / 2.0).floor() * 2.0).max(2.0) as i64,
        height: ((sh * scale / 2.0).floor() * 2.0).max(2.0) as i64,
    }
}
