// Hand-written twin of job.pruv, including the L0 EXIF path.
use super::{decode_with, encode};

fn read_u16(b: &[u8], i: usize, little: bool) -> usize {
    let bytes = [b[i], b[i + 1]];
    usize::from(if little {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    })
}

fn read_u32(b: &[u8], i: usize, little: bool) -> usize {
    let bytes = [b[i], b[i + 1], b[i + 2], b[i + 3]];
    (if little {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    }) as usize
}

fn orientation_from_tiff(b: &[u8], tiff: usize, end: usize) -> i64 {
    if tiff + 8 > end {
        return 1;
    }
    let little = match &b[tiff..tiff + 2] {
        b"II" => true,
        b"MM" => false,
        _ => return 1,
    };
    if read_u16(b, tiff + 2, little) != 42 {
        return 1;
    }
    let Some(ifd) = tiff.checked_add(read_u32(b, tiff + 4, little)) else {
        return 1;
    };
    if ifd > end - 2 {
        return 1;
    }
    for i in 0..read_u16(b, ifd, little) {
        let entry = ifd + 2 + i * 12;
        if entry + 12 > end {
            return 1;
        }
        if read_u16(b, entry, little) == 274 {
            let value = read_u16(b, entry + 8, little);
            return if (1..=8).contains(&value) {
                value as i64
            } else {
                1
            };
        }
    }
    1
}

fn jpeg_orientation(b: &[u8]) -> i64 {
    let mut pos = 2;
    while pos + 4 <= b.len() {
        if b[pos] != 255 {
            return 1;
        }
        match b[pos + 1] {
            255 => pos += 1,
            216 | 1 | 208..=215 => pos += 2,
            218 | 217 => return 1,
            marker => {
                let length = read_u16(b, pos + 2, false);
                if length < 2 {
                    return 1;
                }
                let end = (pos + 2 + length).min(b.len());
                if marker == 225 && pos + 10 <= end && &b[pos + 4..pos + 10] == b"Exif\0\0" {
                    return orientation_from_tiff(b, pos + 10, end);
                }
                pos += 2 + length;
            }
        }
    }
    1
}

fn has_end(data: &[u8]) -> bool {
    let mut pos = 2;
    while pos + 4 <= data.len() {
        if data[pos] != 255 {
            return false;
        }
        match data[pos + 1] {
            255 => pos += 1,
            216 | 1 | 208..=215 => pos += 2,
            marker => {
                let size = read_u16(data, pos + 2, false);
                if size < 2 || marker == 217 {
                    return false;
                }
                pos += 2 + size;
                if marker == 218 {
                    return data
                        .get(pos..)
                        .is_some_and(|scan| scan.windows(2).rev().any(|pair| pair == [255, 217]));
                }
            }
        }
    }
    false
}

pub(super) fn shrink_jpeg(data: &[u8]) -> i64 {
    if data.len() < 4 || !data.starts_with(&[255, 216, 255]) {
        return 2;
    }
    if !has_end(data) {
        return 3;
    }
    decode(data, jpeg_orientation(data))
}
fn decode(data: &[u8], orientation: i64) -> i64 {
    decode_with(data, orientation, allowed, decoded)
}
fn allowed(w: i64, h: i64) -> bool {
    w > 0 && h > 0 && w * h <= 100000000
}
fn scale(side: usize, long: usize) -> usize {
    if long <= 2000 {
        return side;
    }
    ((4000 * side + long) / (2 * long)).max(1)
}
fn edge(i: usize, size: usize, count: usize) -> usize {
    i * size / count
}
fn offset(x: usize, y: usize, w: usize, h: usize, o: i64) -> usize {
    let a = if matches!(o, 2 | 3 | 7 | 8) {
        w - 1 - x
    } else {
        x
    };
    let b = if matches!(o, 3 | 4 | 6 | 7) {
        h - 1 - y
    } else {
        y
    };
    if o >= 5 {
        (a * h + b) * 3
    } else {
        (b * w + a) * 3
    }
}
fn average(sum: u64, n: u64) -> u8 {
    ((sum + n / 2) / n) as u8
}
fn shrink(src: &[u8], w: usize, h: usize, sw: usize, sh: usize, o: i64) -> Vec<u8> {
    let mut dst = vec![0; 3 * sw * sh];
    let mut edges = vec![0; sw + 1];
    for i in 0..=sw {
        edges[i] = edge(i, w, sw);
    }
    for y in 0..sh {
        let top = edge(y, h, sh);
        let bottom = edge(y + 1, h, sh).max(top + 1);
        for x in 0..sw {
            let left = edges[x];
            let right = edges[x + 1].max(left + 1);
            let span = right - left;
            let (mut r, mut g, mut b) = (0, 0, 0);
            for row in top..bottom {
                for col in left..right {
                    let p = 3 * (row * w + col);
                    r += src[p] as u64;
                    g += src[p + 1] as u64;
                    b += src[p + 2] as u64;
                }
            }
            let n = (span * (bottom - top)) as u64;
            let t = offset(x, y, sw, sh, o);
            dst[t] = average(r, n);
            dst[t + 1] = average(g, n);
            dst[t + 2] = average(b, n);
        }
    }
    dst
}
fn decoded(src: &[u8], w: i64, h: i64, o: i64) -> i64 {
    let (w, h) = (w as usize, h as usize);
    let long = w.max(h);
    if long <= 2000 && o == 1 {
        return 1;
    }
    let (sw, sh) = (scale(w, long), scale(h, long));
    let dst = shrink(src, w, h, sw, sh, o);
    let (a, b) = if o >= 5 { (sh, sw) } else { (sw, sh) };
    if encode(&dst, a as i64, b as i64, 85) {
        0
    } else {
        4
    }
}
