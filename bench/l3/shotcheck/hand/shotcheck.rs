pub const fn strip_pixels() -> i64 { 1000000 }
pub const fn board_image_max_bytes() -> i64 { 41943040 }
pub const fn board_image_max_side() -> i64 { 16384 }
pub const fn board_image_max_pixels() -> i64 { 40000000 }
pub const fn board_thumb_max_bytes() -> i64 { 2097152 }
const fn signature_bytes() -> [u8; 8] { [137, 80, 78, 71, 13, 10, 26, 10] }

fn crc_part(initial: i64, part: &[u8]) -> i64 {
    let table = crc_table();
    let mut c = initial;
    let mut i = 0;
    while i < part.len() {
        c = table[((c ^ part[i] as i64) & 255) as usize] ^ (c >> 8);
        i += 1;
    }
    c
}

pub fn crc32(data: &[u8]) -> i64 {
    crc_part(4294967295, data) ^ 4294967295
}

fn be32(n: i64) -> [u8; 4] {
    [((n >> 24) & 255) as u8, ((n >> 16) & 255) as u8,
     ((n >> 8) & 255) as u8, (n & 255) as u8]
}

// Buffer.write with latin1 truncates each UTF-16 unit to a byte.
fn chunk_kind(kind: &str) -> [u8; 4] {
    let bytes = kind.as_bytes();
    let mut out = [0; 4];
    let mut i = 0;
    let mut j = 0;
    while i < 4 {
        let b = bytes[i];
        if b < 128 {
            out[j] = b;
            i += 1;
        } else if b < 224 && i <= 2 {
            out[j] = ((b & 3) << 6) | (bytes[i + 1] & 63);
            i += 2;
        } else if b < 240 && i <= 1 {
            out[j] = ((bytes[i + 1] & 3) << 6) | (bytes[i + 2] & 63);
            i += 3;
        } else if i == 0 && j == 0 {
            let high = ((((b & 7) as i64) << 8)
                | (((bytes[1] & 63) as i64) << 2) | (bytes[2] >> 4) as i64) - 64;
            out[0] = (high & 255) as u8;
            out[1] = ((bytes[2] & 3) << 6) | (bytes[3] & 63);
            break;
        } else {
            break;
        }
        j += 1;
    }
    out
}

fn append_chunk(out: &mut Vec<u8>, kind: &str, data: &[u8]) {
    let tag = chunk_kind(kind);
    let size = be32(data.len() as i64);
    out.extend_from_slice(&size);
    out.extend_from_slice(&tag);
    out.extend_from_slice(data);
    let c = crc_part(crc_part(4294967295, &tag), data) ^ 4294967295;
    let tail = be32(c);
    out.extend_from_slice(&tail);
}

pub fn png_chunk(kind: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 12);
    append_chunk(&mut out, kind, data);
    out
}

fn sub(cur: u8, left: u8) -> u8 {
    ((cur as u16 + 256 - left as u16) % 256) as u8
}

pub fn filter_strip(width: i64, src: &[u8]) -> Vec<u8> {
    let stride = width as usize * 4;
    let count = src.len() / stride;
    let mut out = vec![0; count * (stride + 1)];
    let mut y = 0;
    while y < count {
        let from = y * stride;
        let to = y * (stride + 1);
        out[to] = 1;
        let mut x = 0;
        while x < stride {
            let r = src[from + x + 2];
            let g = src[from + x + 1];
            let b = src[from + x];
            let a = src[from + x + 3];
            let at = to + x + 1;
            if x == 0 {
                out[at] = r;
                out[at + 1] = g;
                out[at + 2] = b;
                out[at + 3] = a;
            } else {
                let p = from + x - 4;
                out[at] = sub(r, src[p + 2]);
                out[at + 1] = sub(g, src[p + 1]);
                out[at + 2] = sub(b, src[p]);
                out[at + 3] = sub(a, src[p + 3]);
            }
            x += 4;
        }
        y += 1;
    }
    out
}

fn ihdr_bytes(width: i64, height: i64) -> [u8; 13] {
    let w = be32(width);
    let h = be32(height);
    [w[0], w[1], w[2], w[3], h[0], h[1], h[2], h[3], 8, 6, 0, 0, 0]
}

pub fn png_file(width: i64, height: i64, idat: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(idat.len() + 57);
    let sig = signature_bytes();
    out.extend_from_slice(&sig);
    let head = ihdr_bytes(width, height);
    append_chunk(&mut out, "IHDR", &head);
    append_chunk(&mut out, "IDAT", idat);
    append_chunk(&mut out, "IEND", &[]);
    out
}

pub fn rows_complete(rows: i64, height: i64) -> bool { rows == height }

pub fn dip_rows(width: i64, scale: f64) -> i64 {
    let mut divisor = width;
    if divisor < 1 { divisor = 1; }
    let rows = (strip_pixels() as f64 / divisor as f64 / scale).floor();
    if !(rows >= 1.0) { return 1; }
    if rows >= 1000000000.0 { return 1000000000; }
    rows as i64
}

pub fn bitmap_rows(length: i64, width: i64) -> i64 {
    let stride = width * 4;
    let rows = length / stride;
    if rows < 1 || length != rows * stride { return -1; }
    rows
}

const fn modifier_matches(index: usize, bytes: &[u8], start: usize, end: usize) -> bool {
    let table = ["command", "cmd", "control", "ctrl", "commandorcontrol", "cmdorctrl",
     "alt", "option", "altgr", "shift", "super", "meta"];
    eq_fold(bytes, start, end, table[index])
}

const fn named_key_matches(index: usize, bytes: &[u8], start: usize, end: usize) -> bool {
    let table = ["f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
     "f13", "f14", "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
     "num0", "num1", "num2", "num3", "num4", "num5", "num6", "num7", "num8", "num9",
     "space", "tab", "capslock", "numlock", "scrolllock", "backspace", "delete", "insert",
     "return", "enter", "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
     "escape", "esc", "plus", "numdec", "numadd", "numsub", "nummult", "numdiv",
     "volumeup", "volumedown", "volumemute", "medianexttrack", "mediaprevioustrack",
     "mediastop", "mediaplaypause", "printscreen"];
    eq_fold(bytes, start, end, table[index])
}

const fn eq_fold(bytes: &[u8], start: usize, end: usize, name: &str) -> bool {
    let key = name.as_bytes();
    if end - start != key.len() { return false; }
    let mut i = 0;
    while i < key.len() {
        let mut byte = bytes[start + i];
        if byte >= 65 && byte <= 90 { byte += 32; }
        if byte != key[i] { return false; }
        i += 1;
    }
    true
}

pub fn valid_accelerator(text: &str) -> bool {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if n == 0 || n > 64 { return false; }
    let mut flags = 0i64;
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let byte = bytes[i];
        if byte >= 128 { return false; }
        if byte == 43 {
            if start == i { return false; }
            let mut j = 0;
            while j < 12 {
                if modifier_matches(j, bytes, start, i) { break; }
                j += 1;
            }
            if j == 12 { return false; }
            let bit = 1i64 << j;
            if flags & bit != 0 { return false; }
            flags |= bit;
            start = i + 1;
        }
        i += 1;
    }
    if start == 0 || start == n { return false; }
    if n - start == 1 {
        let byte = bytes[start];
        return byte >= 33 && byte <= 126 && byte != 43;
    }
    let mut j = 0;
    while j < 68 {
        if named_key_matches(j, bytes, start, n) { return true; }
        j += 1;
    }
    false
}

pub fn parse_shot(original: &[u8], thumb: &[u8], is_object: bool, original_is_bytes: bool,
                  thumb_is_bytes: bool, size_is_int: bool, px_w: i64, px_h: i64) -> i64 {
    if !is_object { return 0; }
    if !original_is_bytes || original.len() < 8 || original.len() as i64 > board_image_max_bytes() { return 0; }
    let sig = signature_bytes();
    if original[0] != sig[0] || original[1] != sig[1] || original[2] != sig[2]
        || original[3] != sig[3] || original[4] != sig[4] || original[5] != sig[5]
        || original[6] != sig[6] || original[7] != sig[7] { return 0; }
    if !size_is_int { return 0; }
    if px_w < 1 || px_h < 1 || px_w > board_image_max_side() || px_h > board_image_max_side()
        || px_w * px_h > board_image_max_pixels() { return 0; }
    if thumb_is_bytes && thumb.len() > 12 && thumb[0] == 82 && thumb[1] == 73
        && thumb[2] == 70 && thumb[3] == 70 && thumb[8] == 87 && thumb[9] == 69
        && thumb[10] == 66 && thumb[11] == 80 && thumb.len() as i64 <= board_thumb_max_bytes() { return 2; }
    1
}

pub struct Region { pub ok: bool, pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

pub fn parse_region(is_object: bool, all_numbers: bool, frame_w: f64, frame_h: f64,
                    x: f64, y: f64, w: f64, h: f64) -> Region {
    if !is_object || !all_numbers || !(frame_w > 0.0) || !(frame_h > 0.0)
        || !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite()
        || x < 0.0 || y < 0.0 || x >= 1.0 || y >= 1.0 || !(w > 0.0) || !(h > 0.0)
        || x + w > 1.0001 || y + h > 1.0001 {
        return Region { ok: false, x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
    }
    Region { ok: true, x, y, w: w.min(1.0 - x), h: h.min(1.0 - y) }
}

const fn crc_table() -> [i64; 256] {
    [
    0, 1996959894, 3993919788, 2567524794, 124634137, 1886057615, 3915621685, 2657392035,
    249268274, 2044508324, 3772115230, 2547177864, 162941995, 2125561021, 3887607047, 2428444049,
    498536548, 1789927666, 4089016648, 2227061214, 450548861, 1843258603, 4107580753, 2211677639,
    325883990, 1684777152, 4251122042, 2321926636, 335633487, 1661365465, 4195302755, 2366115317,
    997073096, 1281953886, 3579855332, 2724688242, 1006888145, 1258607687, 3524101629, 2768942443,
    901097722, 1119000684, 3686517206, 2898065728, 853044451, 1172266101, 3705015759, 2882616665,
    651767980, 1373503546, 3369554304, 3218104598, 565507253, 1454621731, 3485111705, 3099436303,
    671266974, 1594198024, 3322730930, 2970347812, 795835527, 1483230225, 3244367275, 3060149565,
    1994146192, 31158534, 2563907772, 4023717930, 1907459465, 112637215, 2680153253, 3904427059,
    2013776290, 251722036, 2517215374, 3775830040, 2137656763, 141376813, 2439277719, 3865271297,
    1802195444, 476864866, 2238001368, 4066508878, 1812370925, 453092731, 2181625025, 4111451223,
    1706088902, 314042704, 2344532202, 4240017532, 1658658271, 366619977, 2362670323, 4224994405,
    1303535960, 984961486, 2747007092, 3569037538, 1256170817, 1037604311, 2765210733, 3554079995,
    1131014506, 879679996, 2909243462, 3663771856, 1141124467, 855842277, 2852801631, 3708648649,
    1342533948, 654459306, 3188396048, 3373015174, 1466479909, 544179635, 3110523913, 3462522015,
    1591671054, 702138776, 2966460450, 3352799412, 1504918807, 783551873, 3082640443, 3233442989,
    3988292384, 2596254646, 62317068, 1957810842, 3939845945, 2647816111, 81470997, 1943803523,
    3814918930, 2489596804, 225274430, 2053790376, 3826175755, 2466906013, 167816743, 2097651377,
    4027552580, 2265490386, 503444072, 1762050814, 4150417245, 2154129355, 426522225, 1852507879,
    4275313526, 2312317920, 282753626, 1742555852, 4189708143, 2394877945, 397917763, 1622183637,
    3604390888, 2714866558, 953729732, 1340076626, 3518719985, 2797360999, 1068828381, 1219638859,
    3624741850, 2936675148, 906185462, 1090812512, 3747672003, 2825379669, 829329135, 1181335161,
    3412177804, 3160834842, 628085408, 1382605366, 3423369109, 3138078467, 570562233, 1426400815,
    3317316542, 2998733608, 733239954, 1555261956, 3268935591, 3050360625, 752459403, 1541320221,
    2607071920, 3965973030, 1969922972, 40735498, 2617837225, 3943577151, 1913087877, 83908371,
    2512341634, 3803740692, 2075208622, 213261112, 2463272603, 3855990285, 2094854071, 198958881,
    2262029012, 4057260610, 1759359992, 534414190, 2176718541, 4139329115, 1873836001, 414664567,
    2282248934, 4279200368, 1711684554, 285281116, 2405801727, 4167216745, 1634467795, 376229701,
    2685067896, 3608007406, 1308918612, 956543938, 2808555105, 3495958263, 1231636301, 1047427035,
    2932959818, 3654703836, 1088359270, 936918000, 2847714899, 3736837829, 1202900863, 817233897,
    3183342108, 3401237130, 1404277552, 615818150, 3134207493, 3453421203, 1423857449, 601450431,
    3009837614, 3294710456, 1567103746, 711928724, 3020668471, 3272380065, 1510334235, 755167117,
    ]
}

pub fn png_signature() -> Vec<u8> {
    let bytes = signature_bytes();
    let mut out = Vec::with_capacity(8);
    out.extend_from_slice(&bytes);
    out
}

pub fn png_ihdr(width: i64, height: i64) -> Vec<u8> {
    let bytes = ihdr_bytes(width, height);
    let mut out = Vec::with_capacity(13);
    out.extend_from_slice(&bytes);
    out
}
