struct Size {
    width: f64,
    height: f64,
}

#[derive(PartialEq)]
enum Quality {
    Best,
}

struct Resize {
    width: f64,
    height: f64,
    quality: Quality,
}

enum Fit {
    Keep,
    Resize(Resize),
}

pub struct Observation {
    pub get_size_calls: i64,
    pub resize_calls: i64,
    pub returned_original: bool,
    pub returned_resize: bool,
    pub width: f64,
    pub height: f64,
    pub best: bool,
}

fn resize_side(length: f64, scale: f64) -> f64 {
    (length * scale).round().max(1.0)
}

fn fit_image(size: Size, side: f64) -> Fit {
    let long = size.width.max(size.height);
    if long <= side {
        return Fit::Keep;
    }

    let scale = side / long;
    Fit::Resize(Resize {
        width: resize_side(size.width, scale),
        height: resize_side(size.height, scale),
        quality: Quality::Best,
    })
}

pub fn observe(width: f64, height: f64, side: f64) -> Observation {
    match fit_image(Size { width, height }, side) {
        Fit::Keep => Observation {
            get_size_calls: 1,
            resize_calls: 0,
            returned_original: true,
            returned_resize: false,
            width: 0.0,
            height: 0.0,
            best: false,
        },
        Fit::Resize(request) => Observation {
            get_size_calls: 1,
            resize_calls: 1,
            returned_original: false,
            returned_resize: true,
            width: request.width,
            height: request.height,
            best: request.quality == Quality::Best,
        },
    }
}
