#![allow(dead_code)]

// ---------------------------------------------------------------- step (encodePng's null check and thinning step)
// 0 when encodePng returns null; else the smallest s >= 1 with s * s * max_pixels >= width * height (1 when the image
// fits). Callers keep width, height <= 2^24 and 1 <= max_pixels <= 2^48.
pub fn png_step(width: i64, height: i64, kind: i64, max_pixels: i64) -> i64 {
    if !(width > 0 && height > 0) || kind < 1 || kind > 3 {
        return 0;
    }
    let n = width * height;
    let mut step: i64 = 1;
    if n > max_pixels {
        let t = (n + max_pixels - 1) / max_pixels;
        let mut lo: i64 = 1;
        let mut hi: i64 = 16777216;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if mid * mid >= t {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        step = hi;
    }
    if width / step < 1 || height / step < 1 {
        return 0;
    }
    step
}

// ---------------------------------------------------------------- raw rows
// The alpha mix of a channel over white paper: round(d * a / 255 + 255 * (1 - a / 255)) on integers.
fn mix(d: i64, a: i64) -> i64 {
    (2 * (d * a + 255 * (255 - a)) + 255) / 510
}

// The filtered rows (filter byte 0 + pixels) of the image thinned by `step`; kind 1 = 1-bit (MSB first, rows padded
// to bytes; inverted when most sampled bits are 0), 2 = RGB, 3 = RGBA over white. Callers pass a step from png_step
// and the full pixel data.
pub fn png_raw(width: i64, height: i64, kind: i64, data: &[u8], step: i64) -> Vec<u8> {
    let out_w = width / step;
    let out_h = height / step;
    let mut channels: i64 = 3;
    if kind == 1 {
        channels = 1;
    }
    let row_bytes = 1 + out_w * channels;
    let mut raw = vec![0u8; (row_bytes * out_h) as usize];
    if kind == 1 {
        let bit_row = (width + 7) >> 3;
        let mut white: i64 = 0;
        let mut y: i64 = 0;
        while y < out_h {
            let sy = y * step;
            let mut at = y * row_bytes + 1;
            let mut x: i64 = 0;
            while x < out_w {
                let sx = x * step;
                let bit =
                    ((data[(sy * bit_row + (sx >> 3)) as usize] as i64) >> (7 - (sx & 7))) & 1;
                if bit != 0 {
                    raw[at as usize] = 255;
                }
                white += bit;
                at += 1;
                x += 1;
            }
            y += 1;
        }
        if white * 2 < out_w * out_h {
            let mut iy: i64 = 0;
            while iy < out_h {
                let mut to = iy * row_bytes + 1;
                let mut ix: i64 = 0;
                while ix < out_w {
                    raw[to as usize] = 255 - raw[to as usize];
                    to += 1;
                    ix += 1;
                }
                iy += 1;
            }
        }
    } else if kind == 2 {
        let mut y: i64 = 0;
        while y < out_h {
            let sy = y * step;
            let mut at = y * row_bytes + 1;
            let mut x: i64 = 0;
            while x < out_w {
                let from = (sy * width + x * step) * 3;
                raw[at as usize] = data[from as usize];
                raw[at as usize + 1] = data[from as usize + 1];
                raw[at as usize + 2] = data[from as usize + 2];
                at += 3;
                x += 1;
            }
            y += 1;
        }
    } else {
        let mut y: i64 = 0;
        while y < out_h {
            let sy = y * step;
            let mut at = y * row_bytes + 1;
            let mut x: i64 = 0;
            while x < out_w {
                let from = (sy * width + x * step) * 4;
                let a = data[from as usize + 3] as i64;
                raw[at as usize] = mix(data[from as usize] as i64, a) as u8;
                raw[at as usize + 1] = mix(data[from as usize + 1] as i64, a) as u8;
                raw[at as usize + 2] = mix(data[from as usize + 2] as i64, a) as u8;
                at += 3;
                x += 1;
            }
            y += 1;
        }
    }
    raw
}

// ---------------------------------------------------------------- IHDR body
// width, height (big-endian u32), bit depth 8, color type 0 (gray, kind 1) or 2 (RGB), then three zero bytes.
pub fn png_ihdr(out_w: i64, out_h: i64, kind: i64) -> Vec<u8> {
    let mut header = vec![0u8; 13];
    header[0..4].copy_from_slice(&(out_w as u32).to_be_bytes());
    header[4..8].copy_from_slice(&(out_h as u32).to_be_bytes());
    header[8] = 8;
    if kind != 1 {
        header[9] = 2;
    }
    header
}

// ---------------------------------------------------------------- chunk
// The CRC-32 table (reflected polynomial 0xEDB88320) as a fn, as in png.pruv.
fn crc_table() -> [i64; 256] {
    [
        0, 1996959894, 3993919788, 2567524794, 124634137, 1886057615, 3915621685, 2657392035,
        249268274, 2044508324, 3772115230, 2547177864, 162941995, 2125561021, 3887607047,
        2428444049, 498536548, 1789927666, 4089016648, 2227061214, 450548861, 1843258603,
        4107580753, 2211677639, 325883990, 1684777152, 4251122042, 2321926636, 335633487,
        1661365465, 4195302755, 2366115317, 997073096, 1281953886, 3579855332, 2724688242,
        1006888145, 1258607687, 3524101629, 2768942443, 901097722, 1119000684, 3686517206,
        2898065728, 853044451, 1172266101, 3705015759, 2882616665, 651767980, 1373503546,
        3369554304, 3218104598, 565507253, 1454621731, 3485111705, 3099436303, 671266974,
        1594198024, 3322730930, 2970347812, 795835527, 1483230225, 3244367275, 3060149565,
        1994146192, 31158534, 2563907772, 4023717930, 1907459465, 112637215, 2680153253,
        3904427059, 2013776290, 251722036, 2517215374, 3775830040, 2137656763, 141376813,
        2439277719, 3865271297, 1802195444, 476864866, 2238001368, 4066508878, 1812370925,
        453092731, 2181625025, 4111451223, 1706088902, 314042704, 2344532202, 4240017532,
        1658658271, 366619977, 2362670323, 4224994405, 1303535960, 984961486, 2747007092,
        3569037538, 1256170817, 1037604311, 2765210733, 3554079995, 1131014506, 879679996,
        2909243462, 3663771856, 1141124467, 855842277, 2852801631, 3708648649, 1342533948,
        654459306, 3188396048, 3373015174, 1466479909, 544179635, 3110523913, 3462522015,
        1591671054, 702138776, 2966460450, 3352799412, 1504918807, 783551873, 3082640443,
        3233442989, 3988292384, 2596254646, 62317068, 1957810842, 3939845945, 2647816111, 81470997,
        1943803523, 3814918930, 2489596804, 225274430, 2053790376, 3826175755, 2466906013,
        167816743, 2097651377, 4027552580, 2265490386, 503444072, 1762050814, 4150417245,
        2154129355, 426522225, 1852507879, 4275313526, 2312317920, 282753626, 1742555852,
        4189708143, 2394877945, 397917763, 1622183637, 3604390888, 2714866558, 953729732,
        1340076626, 3518719985, 2797360999, 1068828381, 1219638859, 3624741850, 2936675148,
        906185462, 1090812512, 3747672003, 2825379669, 829329135, 1181335161, 3412177804,
        3160834842, 628085408, 1382605366, 3423369109, 3138078467, 570562233, 1426400815,
        3317316542, 2998733608, 733239954, 1555261956, 3268935591, 3050360625, 752459403,
        1541320221, 2607071920, 3965973030, 1969922972, 40735498, 2617837225, 3943577151,
        1913087877, 83908371, 2512341634, 3803740692, 2075208622, 213261112, 2463272603,
        3855990285, 2094854071, 198958881, 2262029012, 4057260610, 1759359992, 534414190,
        2176718541, 4139329115, 1873836001, 414664567, 2282248934, 4279200368, 1711684554,
        285281116, 2405801727, 4167216745, 1634467795, 376229701, 2685067896, 3608007406,
        1308918612, 956543938, 2808555105, 3495958263, 1231636301, 1047427035, 2932959818,
        3654703836, 1088359270, 936918000, 2847714899, 3736837829, 1202900863, 817233897,
        3183342108, 3401237130, 1404277552, 615818150, 3134207493, 3453421203, 1423857449,
        601450431, 3009837614, 3294710456, 1567103746, 711928724, 3020668471, 3272380065,
        1510334235, 755167117,
    ]
}

// length (big-endian u32), the 4 tag bytes, body, CRC-32 of tag + body (big-endian u32). The tag is 4 ASCII bytes.
pub fn png_chunk(tag: &str, body: &[u8]) -> Vec<u8> {
    let n = body.len() as i64;
    let mut out: Vec<u8> = Vec::new();
    out.reserve_exact((n + 12) as usize);
    let l3 = n & 255;
    out.extend_from_slice(&[
        ((n >> 24) & 255) as u8,
        ((n >> 16) & 255) as u8,
        ((n >> 8) & 255) as u8,
        l3 as u8,
    ]);
    out.extend_from_slice(&tag.as_bytes()[0..4]);
    out.extend_from_slice(body);
    let table = crc_table();
    let mut c: i64 = 4294967295;
    let mut i: i64 = 4;
    while i < n + 8 {
        c = table[((c ^ out[i as usize] as i64) & 255) as usize] ^ (c >> 8);
        i += 1;
    }
    c ^= 4294967295;
    out.extend_from_slice(&[
        ((c >> 24) & 255) as u8,
        ((c >> 16) & 255) as u8,
        ((c >> 8) & 255) as u8,
        (c & 255) as u8,
    ]);
    out
}

fn block_header(out: &mut Vec<u8>, last: bool, n: u16) {
    out.push(last as u8);
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&(!n).to_le_bytes());
}
fn zlib(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + raw.len() + 5 * raw.len().div_ceil(65535));
    out.extend_from_slice(&[120, 1]);
    // Reduce Adler-32 once per stored block. a stays below 2^24 and b below 2^40.
    let (mut a, mut b) = (1i64, 0i64);
    let mut at = 0;
    while at < raw.len() {
        let n = (raw.len() - at).min(65535);
        block_header(&mut out, at + n == raw.len(), n as u16);
        out.extend_from_slice(&raw[at..at + n]);
        for &v in &raw[at..at + n] {
            a += i64::from(v);
            b += a;
        }
        a %= 65521;
        b %= 65521;
        at += n;
    }
    out.extend_from_slice(&(((b << 16) | a) as u32).to_be_bytes());
    out
}
fn encode_png(w: i64, h: i64, k: i64, d: &[u8], max: i64) -> Option<Vec<u8>> {
    let step = png_step(w, h, k, max);
    if step == 0 {
        return None;
    }
    let needed = match k {
        1 => h * ((w + 7) >> 3),
        2 => w * h * 3,
        _ => w * h * 4,
    } as usize;
    if d.len() < needed {
        let mut padded = vec![0; needed];
        let mut used = d.len();
        if k == 3 {
            used -= used % 4;
            for i in (used + 3..needed).step_by(4) {
                padded[i] = 255;
            }
        }
        padded[..used].copy_from_slice(&d[..used]);
        return Some(render(w, h, k, &padded, step));
    }
    Some(render(w, h, k, d, step))
}
fn render(w: i64, h: i64, k: i64, d: &[u8], step: i64) -> Vec<u8> {
    let raw = png_raw(w, h, k, d, step);
    let header = png_ihdr(w / step, h / step, k);
    let deflated = zlib(&raw);
    let ihdr = png_chunk("IHDR", &header);
    let idat = png_chunk("IDAT", &deflated);
    let iend = png_chunk("IEND", &[]);
    let mut out = Vec::with_capacity(8 + ihdr.len() + idat.len() + iend.len());
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&ihdr);
    out.extend_from_slice(&idat);
    out.extend_from_slice(&iend);
    out
}
pub fn png_bytes(w: i64, h: i64, k: i64, d: &[u8], max: i64) -> Vec<u8> {
    encode_png(w, h, k, d, max).unwrap_or_default()
}
