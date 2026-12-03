// LMAP-F hand Rust: f64 geometry from three Lair pieces (Lair commit 657ef63e), written first, as a Rust programmer
// writes the job. root.pruv ports this file with the same structure (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- rounding (Math.round on values >= 0)
// JS Math.round gives the nearest integer with ties toward +infinity. For x >= 0 that is the truncation plus one when
// the fraction is at least one half; `x - trunc(x)` is exact, so this is the IEEE answer with no floor (Pruv has
// truncation and `fract`, no round or floor: LG-20). Every caller keeps x >= 0.
fn round_half_up(x: f64) -> i64 {
    let whole = x as i64;
    if x.fract() >= 0.5 {
        whole + 1
    } else {
        whole
    }
}

// ---------------------------------------------------------------- desktop/browser/zoom.ts
pub const ZOOM_MIN: f64 = 0.25;
pub const ZOOM_MAX: f64 = 5.0;
pub const SAME: f64 = 0.001;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ZoomLayout {
    pub view_width: f64,
    pub offset: i64,
    pub factor: f64,
    pub css_width: i64,
    pub css_height: i64,
}

// width/height: the slot (window DIP); target: the chosen CSS width (None or 0: the whole slot); user: the person's
// zoom. A narrower target is centred, a wider one lowers the placement factor.
pub fn zoom_layout(width: f64, height: f64, target: Option<f64>, user: f64) -> ZoomLayout {
    let mut view_width = width;
    let mut offset: i64 = 0;
    let mut place = 1.0;
    match target {
        Some(t) if t != 0.0 && t != width => {
            if t < width {
                view_width = t;
                offset = ((width - t) / 2.0) as i64;
            } else {
                place = width / t;
            }
        }
        _ => {}
    }
    let factor = ZOOM_MAX.min(ZOOM_MIN.max(place * user));
    ZoomLayout {
        view_width,
        offset,
        factor,
        css_width: round_half_up(view_width / factor),
        css_height: round_half_up(height / factor),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZoomStep {
    In,
    Out,
    Reset,
}

// Chromium's zoom steps. Between two steps `In`/`Out` go to the neighbour step; at an end the value stays.
pub fn step_zoom(current: f64, step: ZoomStep) -> f64 {
    let steps: [f64; 17] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0];
    match step {
        ZoomStep::Reset => 1.0,
        ZoomStep::In => {
            for value in steps {
                if value > current + SAME {
                    return value;
                }
            }
            current
        }
        ZoomStep::Out => {
            let mut index = steps.len();
            while index > 0 {
                index -= 1;
                if steps[index] < current - SAME {
                    return steps[index];
                }
            }
            current
        }
    }
}

pub fn same_zoom(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME
}

// ---------------------------------------------------------------- capture/overlay.ts (select window geometry)
pub const MIN_SELECTION: f64 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Crop {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

// Frame pixels per CSS px of the window (`measure`): the frame size over the client size, at least 1 px of client.
pub fn pixel_scale(frame: i64, view: i64) -> f64 {
    frame as f64 / view.max(1) as f64
}

// A pointer coordinate kept inside the window (`point`).
fn clamp_point(v: f64, view: i64) -> f64 {
    0.0f64.max((view as f64).min(v))
}

// The dragged rectangle in CSS px (`rect`).
fn drag_rect(ax: f64, ay: f64, cx: f64, cy: f64) -> Region {
    Region { x: ax.min(cx), y: ay.min(cy), w: (cx - ax).abs(), h: (cy - ay).abs() }
}

// The size label while dragging (`paint`): the rectangle in frame pixels.
pub fn selection_size(frame_w: i64, frame_h: i64, view_w: i64, view_h: i64, ax: f64, ay: f64, cx: f64, cy: f64) -> Crop {
    let scale_x = pixel_scale(frame_w, view_w);
    let scale_y = pixel_scale(frame_h, view_h);
    let r = drag_rect(clamp_point(ax, view_w), clamp_point(ay, view_h), clamp_point(cx, view_w), clamp_point(cy, view_h));
    Crop { x: 0, y: 0, w: round_half_up(r.w * scale_x), h: round_half_up(r.h * scale_y) }
}

// The crop on pointerup: None below the minimum selection, otherwise the frame pixels inside the frame.
pub fn selection_crop(frame_w: i64, frame_h: i64, view_w: i64, view_h: i64, ax: f64, ay: f64, cx: f64, cy: f64) -> Option<Crop> {
    let scale_x = pixel_scale(frame_w, view_w);
    let scale_y = pixel_scale(frame_h, view_h);
    let r = drag_rect(clamp_point(ax, view_w), clamp_point(ay, view_h), clamp_point(cx, view_w), clamp_point(cy, view_h));
    if r.w < MIN_SELECTION || r.h < MIN_SELECTION {
        return None;
    }
    let x = (frame_w - 1).min(0.max(round_half_up(r.x * scale_x)));
    let y = (frame_h - 1).min(0.max(round_half_up(r.y * scale_y)));
    let w = 1.max((frame_w - x).min(round_half_up(r.w * scale_x)));
    let h = 1.max((frame_h - y).min(round_half_up(r.h * scale_y)));
    Some(Crop { x, y, w, h })
}

// The recording region: the crop as 0..1 parts of the frame.
pub fn record_region(frame_w: i64, frame_h: i64, crop: Crop) -> Region {
    Region {
        x: crop.x as f64 / frame_w as f64,
        y: crop.y as f64 / frame_h as f64,
        w: crop.w as f64 / frame_w as f64,
        h: crop.h as f64 / frame_h as f64,
    }
}

// grab mode with a preset 0..1 region: the region times the frame, kept inside the frame.
pub fn grab_crop(frame_w: i64, frame_h: i64, region: Region) -> Crop {
    let x = (frame_w - 1).min(0.max(round_half_up(region.x * frame_w as f64)));
    let y = (frame_h - 1).min(0.max(round_half_up(region.y * frame_h as f64)));
    let w = 1.max((frame_w - x).min(round_half_up(region.w * frame_w as f64)));
    let h = 1.max((frame_h - y).min(round_half_up(region.h * frame_h as f64)));
    Crop { x, y, w, h }
}

// ---------------------------------------------------------------- backend/system-resources/sample.ts (CPU ratio)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CpuTotals {
    pub idle: f64,
    pub total: f64,
}

// The idle and total CPU time over all cores (`os.cpus()` times, one slice per field, same length).
pub fn cpu_totals(user: &[f64], nice: &[f64], sys: &[f64], idle: &[f64], irq: &[f64]) -> CpuTotals {
    let mut idle_sum = 0.0;
    let mut total = 0.0;
    for i in 0..idle.len() {
        idle_sum += idle[i];
        total += user[i] + nice[i] + sys[i] + idle[i] + irq[i];
    }
    CpuTotals { idle: idle_sum, total }
}

// A percentage is known only with an earlier sample and more total time since it (TS returns null otherwise).
pub fn cpu_known(seen: bool, before: CpuTotals, now: CpuTotals) -> bool {
    seen && !(now.total <= before.total)
}

// Busy share since the earlier sample in %, kept in 0..100 and rounded to one decimal.
pub fn cpu_percent(before: CpuTotals, now: CpuTotals) -> f64 {
    let busy = 100.0 * (1.0 - (now.idle - before.idle) / (now.total - before.total));
    let kept = 100.0f64.min(0.0f64.max(busy));
    round_half_up(kept * 10.0) as f64 / 10.0
}
