// LMAP-AL hand Rust: the JPEG orientation and shrink kernels of Lair src/documents/image-shrink.ts (commit 657ef63e),
// written first, as a Rust programmer writes the job. root.pruv ports this file with the same structure (README.md).
// `shrinkJpeg` (jpeg-js decode / encode, f64 scale size) is not ported.
#![allow(dead_code)]

pub const IMAGE_LONG_SIDE: i64 = 2000;

pub fn image_long_side() -> i64 {
    IMAGE_LONG_SIDE
}

// ---------------------------------------------------------------- isJpeg
// SOI (FF D8 FF) and at least 4 bytes.
pub fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff
}

// ---------------------------------------------------------------- orientationFromTiff
// The TS `u16` / `u32` closures over `little`: private functions with a bool parameter. `>>> 0` is an i64 in 0..2^32.
fn u16_at(bytes: &[u8], at: i64, little: bool) -> i64 {
    let a = at as usize;
    if little {
        return u16::from_le_bytes([bytes[a], bytes[a + 1]]) as i64;
    }
    u16::from_be_bytes([bytes[a], bytes[a + 1]]) as i64
}

fn u32_at(bytes: &[u8], at: i64, little: bool) -> i64 {
    let a = at as usize;
    if little {
        return u32::from_le_bytes([bytes[a], bytes[a + 1], bytes[a + 2], bytes[a + 3]]) as i64;
    }
    u32::from_be_bytes([bytes[a], bytes[a + 1], bytes[a + 2], bytes[a + 3]]) as i64
}

// IFD0's orientation tag (0x0112) of the TIFF header at `tiff`; reads stay below `end`. Out of range or broken: 1.
// The caller keeps 0 <= tiff and end <= bytes.len().
pub fn orientation_from_tiff(bytes: &[u8], tiff: i64, end: i64) -> i64 {
    if tiff + 8 > end {
        return 1;
    }
    let mut little = false;
    if bytes[tiff as usize] == 0x49 && bytes[tiff as usize + 1] == 0x49 {
        little = true;
    } else if bytes[tiff as usize] == 0x4d && bytes[tiff as usize + 1] == 0x4d {
        little = false;
    } else {
        return 1;
    }
    if u16_at(bytes, tiff + 2, little) != 42 {
        return 1;
    }
    let ifd = tiff + u32_at(bytes, tiff + 4, little);
    if ifd + 2 > end {
        return 1;
    }
    let count = u16_at(bytes, ifd, little);
    let mut i: i64 = 0;
    while i < count {
        let entry = ifd + 2 + i * 12;
        if entry + 12 > end {
            return 1;
        }
        if u16_at(bytes, entry, little) != 0x0112 {
            i += 1;
            continue;
        }
        let value = u16_at(bytes, entry + 8, little);
        if value >= 1 && value <= 8 {
            return value;
        }
        return 1;
    }
    1
}

// ---------------------------------------------------------------- readOrientation
// The orientation (1..8) from the APP1 Exif segment; missing or broken: 1.
pub fn read_orientation(bytes: &[u8]) -> i64 {
    let n = bytes.len() as i64;
    let mut pos: i64 = 2;
    while pos + 4 <= n {
        let p = pos as usize;
        if bytes[p] != 0xff {
            return 1;
        }
        let marker = bytes[p + 1] as i64;
        if marker == 0xff {
            pos += 1;
            continue;
        }
        if marker == 0xd8 || marker == 0x01 || (marker >= 0xd0 && marker <= 0xd7) {
            pos += 2;
            continue;
        }
        if marker == 0xda || marker == 0xd9 {
            return 1;
        }
        let length = u16::from_be_bytes([bytes[p + 2], bytes[p + 3]]) as i64;
        if length < 2 {
            return 1;
        }
        let mut end = pos + 2 + length;
        if end > n {
            end = n;
        }
        if marker == 0xe1 && pos + 10 <= end
            && bytes[p + 4] == 0x45 && bytes[p + 5] == 0x78 && bytes[p + 6] == 0x69 && bytes[p + 7] == 0x66
            && bytes[p + 8] == 0 && bytes[p + 9] == 0
        {
            return orientation_from_tiff(bytes, pos + 10, end);
        }
        pos += 2 + length;
    }
    1
}

// ---------------------------------------------------------------- boxShrink
// Area average (box) of RGBA `src` (width x height) down to out_width x out_height; alpha 255.
// `Math.floor(a * b / c)` of non-negative integers is the i64 quotient; `Math.round(r / n)` is (2r + n) / (2n)
// (README.md has the exactness argument). The caller keeps src.len() == width * height * 4 and every size >= 1.
pub fn box_shrink(src: &[u8], width: i64, height: i64, out_width: i64, out_height: i64) -> Vec<u8> {
    let mut out = vec![0u8; (out_width * out_height * 4) as usize];
    let mut x_edges = vec![0i64; (out_width + 1) as usize];
    let mut e: i64 = 0;
    while e <= out_width {
        x_edges[e as usize] = e * width / out_width;
        e += 1;
    }
    let mut write: i64 = 0;
    let mut oy: i64 = 0;
    while oy < out_height {
        let y0 = oy * height / out_height;
        let mut y1 = (oy + 1) * height / out_height;
        if y1 < y0 + 1 {
            y1 = y0 + 1;
        }
        let mut ox: i64 = 0;
        while ox < out_width {
            let x0 = x_edges[ox as usize];
            let mut x1 = x_edges[ox as usize + 1];
            if x1 < x0 + 1 {
                x1 = x0 + 1;
            }
            let mut r: i64 = 0;
            let mut g: i64 = 0;
            let mut b: i64 = 0;
            let mut y = y0;
            while y < y1 {
                let mut read = (y * width + x0) * 4;
                let mut x = x0;
                while x < x1 {
                    r += src[read as usize] as i64;
                    g += src[read as usize + 1] as i64;
                    b += src[read as usize + 2] as i64;
                    read += 4;
                    x += 1;
                }
                y += 1;
            }
            let n = (y1 - y0) * (x1 - x0);
            out[write as usize] = ((2 * r + n) / (2 * n)) as u8;
            out[write as usize + 1] = ((2 * g + n) / (2 * n)) as u8;
            out[write as usize + 2] = ((2 * b + n) / (2 * n)) as u8;
            out[write as usize + 3] = 255;
            write += 4;
            ox += 1;
        }
        oy += 1;
    }
    out
}

// ---------------------------------------------------------------- applyOrientation
// EXIF orientation 2..8 applied to the pixels (5..8 swap width and height). The `{data, width, height}` result is
// three functions: the pixels (orientation 1 hands `pixels` back unchanged, as TS returns the same array), and the
// width and height. A `Uint32Array` element move is a 4-byte copy. The caller keeps 1 <= orientation <= 8 and
// pixels.len() == width * height * 4.
pub fn oriented_width(width: i64, height: i64, orientation: i64) -> i64 {
    if orientation >= 5 {
        return height;
    }
    width
}

pub fn oriented_height(width: i64, height: i64, orientation: i64) -> i64 {
    if orientation >= 5 {
        return width;
    }
    height
}

pub fn apply_orientation(pixels: Vec<u8>, width: i64, height: i64, orientation: i64) -> Vec<u8> {
    if orientation == 1 {
        return pixels;
    }
    let swap = orientation >= 5;
    let mut out_width = width;
    let mut out_height = height;
    if swap {
        out_width = height;
        out_height = width;
    }
    let mut out = vec![0u8; (out_width * out_height * 4) as usize];
    let mut y: i64 = 0;
    while y < height {
        let mut x: i64 = 0;
        while x < width {
            let mut dx = x;
            let mut dy = y;
            if orientation == 2 {
                dx = width - 1 - x;
            } else if orientation == 3 {
                dx = width - 1 - x;
                dy = height - 1 - y;
            } else if orientation == 4 {
                dy = height - 1 - y;
            } else if orientation == 5 {
                dx = y;
                dy = x;
            } else if orientation == 6 {
                dx = height - 1 - y;
                dy = x;
            } else if orientation == 7 {
                dx = height - 1 - y;
                dy = width - 1 - x;
            } else {
                dx = y;
                dy = width - 1 - x;
            }
            let to = ((dy * out_width + dx) * 4) as usize;
            let from = ((y * width + x) * 4) as usize;
            out[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
            x += 1;
        }
        y += 1;
    }
    out
}
