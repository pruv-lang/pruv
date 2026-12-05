// LMAP-GA: capture-board clip checks from Lair 2572645e.
use std::fmt::Write;

pub fn clip_max_ms() -> i64 {
    return 600000;
}

pub fn duration_slack_ms() -> i64 {
    return 2000;
}

pub fn image_max_side() -> i64 {
    return 16384;
}

pub fn thumb_max_bytes() -> i64 {
    return 2097152;
}

pub fn video_max_bytes() -> i64 {
    return 125829120;
}

pub fn frame_max_bytes() -> i64 {
    return 1048576;
}

pub fn max_frames() -> i64 {
    return 8;
}

pub fn header_max_bytes() -> i64 {
    return 65536;
}

pub fn bundle_max_bytes() -> i64 {
    return 146800640;
}

pub fn max_safe_integer() -> i64 {
    return 9007199254740991;
}

pub fn scene_start() -> i64 {
    return 0;
}

pub fn scene_change() -> i64 {
    return 1;
}

pub fn scene_interval() -> i64 {
    return 2;
}

pub fn scene_end() -> i64 {
    return 3;
}

fn suffix(code: i64) -> &'static str {
    if code == 0 {
        return "thumb.webp";
    }
    if code == 1 {
        return "original.png";
    }
    if code == 2 {
        return "clip.webm";
    }
    if code == 3 {
        return "clip.mp4";
    }
    if code == 4 {
        return "frame-0.jpg";
    }
    if code == 5 {
        return "frame-1.jpg";
    }
    if code == 6 {
        return "frame-2.jpg";
    }
    if code == 7 {
        return "frame-3.jpg";
    }
    if code == 8 {
        return "frame-4.jpg";
    }
    if code == 9 {
        return "frame-5.jpg";
    }
    if code == 10 {
        return "frame-6.jpg";
    }
    return "frame-7.jpg";
}

pub fn file_name(version: i64, code: i64) -> String {
    let mut out: String = String::new();
    write!(&mut out, "{version}").unwrap();
    out.push('-');
    let ending = suffix(code);
    out.push_str(ending);
    return out;
}

pub fn duration_code(is_number: bool, ms: f64) -> i64 {
    if !is_number || !ms.is_finite() || ms <= 0.0 {
        return 1;
    }
    if ms > 602000.0 {
        return 2;
    }
    return 0;
}

pub fn int_in_range(value: i64, integer: bool, lo: i64, hi: i64) -> bool {
    return integer && lo <= value && value <= hi;
}

pub fn header_code(
    is_v1: bool,
    mime: i64,
    source: i64,
    duration: i64,
    px_w: i64,
    px_w_int: bool,
    px_h: i64,
    px_h_int: bool,
    poster: i64,
    poster_int: bool,
    video: i64,
    video_int: bool,
    frames_is_array: bool,
    frame_count: i64,
) -> i64 {
    if !is_v1 || mime < 0 || mime > 1 || source < 0 || source > 2 {
        return 1;
    }
    if duration == 1 {
        return 1;
    }
    if duration == 2 {
        return 2;
    }
    if !int_in_range(px_w, px_w_int, 1, image_max_side()) || !int_in_range(px_h, px_h_int, 1, image_max_side()) {
        return 1;
    }
    if !int_in_range(poster, poster_int, 12, max_safe_integer()) || !int_in_range(video, video_int, 12, max_safe_integer()) {
        return 1;
    }
    if poster > thumb_max_bytes() || video > video_max_bytes() {
        return 2;
    }
    if !frames_is_array || frame_count < 1 || frame_count > max_frames() {
        return 1;
    }
    return 0;
}

pub fn frame_code(
    is_object: bool,
    ms_is_number: bool,
    ms: f64,
    duration_ms: f64,
    kind: i64,
    score_is_number: bool,
    score: f64,
    bytes: i64,
    bytes_int: bool,
) -> i64 {
    if !is_object || !ms_is_number || !ms.is_finite() || ms < 0.0 || ms > duration_ms + 2000.0 || kind < scene_start() || kind > scene_end() || !score_is_number || !score.is_finite() || score < 0.0 || !int_in_range(bytes, bytes_int, 3, max_safe_integer()) {
        return 1;
    }
    if bytes > frame_max_bytes() {
        return 2;
    }
    return 0;
}

pub fn u32_le(head: &[u8]) -> i64 {
    return i64::from(head[0]) + 256 * i64::from(head[1]) + 65536 * i64::from(head[2]) + 16777216 * i64::from(head[3]);
}

pub fn header_len(head: &[u8], size: i64) -> i64 {
    if size > bundle_max_bytes() {
        return -2;
    }
    if size < 6 || (head.len() as i64) < 4 {
        return -1;
    }
    let length: i64 = u32_le(head);
    if length < 2 || length > header_max_bytes() || 4 + length > size {
        return -1;
    }
    return length;
}

pub fn is_webp(head: &[u8]) -> bool {
    return (head.len() as i64) >= 12 && head[0] == 82 && head[1] == 73 && head[2] == 70 && head[3] == 70 && head[8] == 87 && head[9] == 69 && head[10] == 66 && head[11] == 80;
}

pub fn is_jpeg(head: &[u8]) -> bool {
    return (head.len() as i64) >= 3 && head[0] == 255 && head[1] == 216 && head[2] == 255;
}

pub fn is_ebml(head: &[u8]) -> bool {
    return (head.len() as i64) >= 4 && head[0] == 26 && head[1] == 69 && head[2] == 223 && head[3] == 163;
}

pub fn is_mp4(head: &[u8]) -> bool {
    return (head.len() as i64) >= 8 && head[4] == 102 && head[5] == 116 && head[6] == 121 && head[7] == 112;
}

pub fn video_head_ok(mime: i64, head: &[u8]) -> bool {
    if mime == 0 {
        return is_ebml(head);
    }
    return mime == 1 && is_mp4(head);
}

pub fn video_variant(mime: i64) -> i64 {
    if mime == 0 {
        return 2;
    }
    if mime == 1 {
        return 3;
    }
    return -1;
}

pub fn layout(
    header_len: i64,
    poster_bytes: i64,
    frame_bytes: &[i64],
    video_bytes: i64,
    size: i64,
) -> Vec<i64> {
    let poster_at: i64 = 4 + header_len;
    let first_frame: i64 = poster_at + poster_bytes;
    let mut total: i64 = 0;
    let mut i: i64 = 0;
    while i < (frame_bytes.len() as i64)
    {
        total = total + frame_bytes[i as usize];
        i = i + 1;
    }
    let mut out: Vec<i64> = Vec::new();
    if first_frame + total + video_bytes != size {
        out.push(1);
        return out;
    }
    out.push(0);
    out.push(poster_at);
    let mut offset: i64 = first_frame;
    i = 0;
    while i < (frame_bytes.len() as i64)
    {
        out.push(offset);
        offset = offset + frame_bytes[i as usize];
        i = i + 1;
    }
    out.push(offset);
    return out;
}
