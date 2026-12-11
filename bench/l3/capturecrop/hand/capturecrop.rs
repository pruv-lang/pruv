#[derive(Clone, Copy)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

struct Geometry {
    area: Region,
    out_w: f64,
    out_h: f64,
    src_x: f64,
    src_y: f64,
    src_w: f64,
    src_h: f64,
}

enum CaptureSize {
    InvalidViewport,
}

pub struct Observation {
    pub valid: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub out_w: f64,
    pub out_h: f64,
    pub src_x: f64,
    pub src_y: f64,
    pub src_w: f64,
    pub src_h: f64,
    pub dst_x: f64,
    pub dst_y: f64,
    pub dst_w: f64,
    pub dst_h: f64,
}

fn clamp_region(region: Region, width: f64, height: f64) -> Region {
    // Return positive zero for both signs of zero, as Math.max(x, 0) does.
    let x = if region.x > 0.0 { region.x.min(width - 1.0) } else { 0.0 };
    let y = if region.y > 0.0 { region.y.min(height - 1.0) } else { 0.0 };
    Region { x, y, w: region.w.min(width - x).max(1.0), h: region.h.min(height - y).max(1.0) }
}

fn output_side(length: f64, scale: f64) -> f64 {
    (length * scale).round().max(1.0)
}

fn capture_geometry(
    width: f64,
    height: f64,
    dpr: f64,
    region: Option<Region>,
    natural_width: f64,
) -> Result<Geometry, CaptureSize> {
    if width < 1.0 || height < 1.0 {
        return Err(CaptureSize::InvalidViewport);
    }

    let device_scale = if dpr == 0.0 { 1.0 } else { dpr };
    let scale = device_scale.min(16000.0 / width.max(height));
    let area = match region {
        Some(requested) => clamp_region(requested, width, height),
        None => Region { x: 0.0, y: 0.0, w: width, h: height },
    };
    let out_w = output_side(area.w, scale);
    let out_h = output_side(area.h, scale);
    let ratio = natural_width / width;
    let source_scale = if ratio == 0.0 { scale } else { ratio };

    Ok(Geometry {
        area,
        out_w,
        out_h,
        src_x: area.x * source_scale,
        src_y: area.y * source_scale,
        src_w: area.w * source_scale,
        src_h: area.h * source_scale,
    })
}

pub fn observe(
    width: f64, height: f64, dpr: f64, present: bool,
    x: f64, y: f64, w: f64, h: f64, natural_width: f64,
) -> Observation {
    let region = if present { Some(Region { x, y, w, h }) } else { None };
    match capture_geometry(width, height, dpr, region, natural_width) {
        Ok(geometry) => Observation {
            valid: true, x: geometry.area.x, y: geometry.area.y, w: geometry.area.w, h: geometry.area.h,
            out_w: geometry.out_w, out_h: geometry.out_h,
            src_x: geometry.src_x, src_y: geometry.src_y, src_w: geometry.src_w, src_h: geometry.src_h,
            dst_x: 0.0, dst_y: 0.0, dst_w: geometry.out_w, dst_h: geometry.out_h,
        },
        Err(CaptureSize::InvalidViewport) => Observation {
            valid: false, x: 0.0, y: 0.0, w: 0.0, h: 0.0, out_w: 0.0, out_h: 0.0,
            src_x: 0.0, src_y: 0.0, src_w: 0.0, src_h: 0.0,
            dst_x: 0.0, dst_y: 0.0, dst_w: 0.0, dst_h: 0.0,
        },
    }
}
