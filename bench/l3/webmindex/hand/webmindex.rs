#[derive(Clone, Copy)]
pub struct Header {
    pub status: i64,
    pub id: i64,
    pub hdr: usize,
    pub size: i64,
}

fn id_segment() -> i64 { return 408125543; }
fn id_seek_head() -> i64 { return 290298740; }
fn id_seek() -> i64 { return 19899; }
fn id_seek_id() -> i64 { return 21419; }
fn id_seek_pos() -> i64 { return 21420; }
fn id_info() -> i64 { return 357149030; }
fn id_timecode_scale() -> i64 { return 2807729; }
fn id_duration() -> i64 { return 17545; }
fn id_tracks() -> i64 { return 374648427; }
fn id_track_entry() -> i64 { return 174; }
fn id_track_number() -> i64 { return 215; }
fn id_track_type() -> i64 { return 131; }
fn id_cluster() -> i64 { return 524531317; }
fn id_timecode() -> i64 { return 231; }
fn id_simple_block() -> i64 { return 163; }
fn id_block_group() -> i64 { return 160; }
fn id_block() -> i64 { return 161; }
fn id_reference_block() -> i64 { return 251; }
fn id_cues() -> i64 { return 475249515; }
fn id_cue_point() -> i64 { return 187; }
fn id_cue_time() -> i64 { return 179; }
fn id_cue_track_positions() -> i64 { return 183; }
fn id_cue_track() -> i64 { return 247; }
fn id_cue_cluster_pos() -> i64 { return 241; }
fn id_cue_rel_pos() -> i64 { return 240; }
fn id_void_el() -> i64 { return 236; }
fn id_tags() -> i64 { return 307544935; }
fn id_chapters() -> i64 { return 272869232; }
fn id_attachments() -> i64 { return 423732329; }

fn level1(id: i64) -> bool {
    return id == id_cluster() || id == id_cues() || id == id_tags() || id == id_tracks()
        || id == id_info() || id == id_seek_head() || id == id_chapters() || id == id_attachments();
}

fn vint_len(first: u8) -> usize {
    if first >= 128 { return 1; }
    if first >= 64 { return 2; }
    if first >= 32 { return 3; }
    if first >= 16 { return 4; }
    if first >= 8 { return 5; }
    if first >= 4 { return 6; }
    if first >= 2 { return 7; }
    if first >= 1 { return 8; }
    return 9;
}

fn avail(n: usize, at: usize, want: usize) -> usize {
    if at >= n { return 0; }
    if n - at < want { return n - at; }
    return want;
}

fn header_error(status: i64) -> Header {
    return Header { status: status, id: 0, hdr: 0, size: 0 };
}

fn parse_header(b: &[u8], at: usize, end: usize, sliced: bool) -> Header {
    let available = avail(end, at, 12);
    if available < 2 { return header_error(1); }
    let id_len = vint_len(b[at]);
    if id_len > 4 { return header_error(2); }
    if id_len >= available { return header_error(1); }
    let first = b[at + id_len];
    let size_len = vint_len(first);
    let hdr = id_len + size_len;
    if size_len > 8 || hdr > available { return header_error(3); }
    let mut id = 0;
    let mut i = 0;
    while i < id_len {
        id = id * 256 + i64::from(b[at + i]);
        i = i + 1;
    }
    let mask = (128_u8 >> (size_len - 1)) - 1;
    let mut size = i64::from(first & mask);
    let mut all_ones = (first & mask) == mask;
    i = 1;
    while i < size_len {
        let byte = b[at + id_len + i];
        size = size * 256 + i64::from(byte);
        if byte != 255 { all_ones = false; }
        i = i + 1;
    }
    if sliced && size > (end - at - hdr) as i64 { return header_error(3); }
    if !sliced && all_ones { size = -1; }
    return Header { status: 0, id: id, hdr: hdr, size: size };
}

pub fn ebml_header(b: &[u8], at: usize) -> Header {
    return parse_header(b, at, b.len(), false);
}

fn uint_of(b: &[u8], start: usize, end: usize) -> i64 {
    let mut p = start;
    let mut value = 0;
    while p < end {
        if value > 35184372088831 { return 9007199254740991; }
        value = value * 256 + i64::from(b[p]);
        p = p + 1;
    }
    return value;
}

fn slice_header(b: &[u8], at: usize, end: usize) -> Header {
    return parse_header(b, at, end, true);
}

pub fn find_video_track(b: &[u8], start: usize, end: usize, hdr: usize) -> i64 {
    if hdr >= end - start { return -1; }
    let mut p = start + hdr;
    while p < end {
        let e = slice_header(b, p, end);
        if e.status != 0 { return -2; }
        let mut q = p + e.hdr;
        let entry_end = q + e.size as usize;
        if e.id == id_track_entry() {
            let mut number = 0;
            let mut kind = 0;
            while q < entry_end {
                let f = slice_header(b, q, end);
                if f.status != 0 { return -2; }
                let payload = q + f.hdr;
                let next = payload + f.size as usize;
                if f.id == id_track_number() { number = uint_of(b, payload, next); }
                if f.id == id_track_type() { kind = uint_of(b, payload, next); }
                q = next;
            }
            if kind == 1 { return number; }
        }
        p = entry_end;
    }
    return -1;
}

fn fail(status: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(1);
    out.push(status);
    return out;
}

pub fn cue_gap(scale: i64) -> i64 {
    let gap = (2000000000 + scale) / (2 * scale);
    if gap < 1 { return 1; }
    return gap;
}

pub fn scan_clusters(b: &[u8], from: usize, end: usize, seg_data: usize, video_track: i64, gap: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(6);
    out.push(0);
    out.push(0);
    let mut max_time = 0;
    let mut last_cue = -gap;
    let mut at = from;
    while at < end {
        let h = ebml_header(b, at);
        if h.status != 0 { return fail(h.status); }
        if h.id == id_cues() || h.id == id_seek_head() { return fail(4); }
        let data_start = at + h.hdr;
        if h.id != id_cluster() {
            if h.size < 0 || h.size as usize + data_start > end { return fail(5); }
            at = data_start + h.size as usize;
        } else {
            let mut cluster_end = end;
            if h.size >= 0 {
                if data_start + h.size as usize > end { return fail(6); }
                cluster_end = data_start + h.size as usize;
            }
            let mut tc = 0;
            let mut p = data_start;
            while p < cluster_end {
                let c = ebml_header(b, p);
                if c.status != 0 { return fail(c.status); }
                if h.size < 0 && level1(c.id) { break; }
                if c.size < 0 { return fail(7); }
                let payload = p + c.hdr;
                let next = payload + c.size as usize;
                if next > cluster_end { return fail(8); }
                if c.id == id_timecode() {
                    tc = uint_of(b, payload, next);
                } else if c.id == id_simple_block() || c.id == id_block_group() {
                    let mut block_at = payload;
                    let mut has_block = true;
                    let mut referenced = false;
                    if c.id == id_block_group() {
                        let mut q = payload;
                        has_block = false;
                        while q < next {
                            let g = ebml_header(b, q);
                            if g.status != 0 { return fail(g.status); }
                            let group_data = q + g.hdr;
                            if g.size < 0 || group_data + g.size as usize > next { return fail(9); }
                            if g.id == id_block() {
                                block_at = group_data;
                                has_block = true;
                            } else if g.id == id_reference_block() {
                                referenced = true;
                            }
                            q = group_data + g.size as usize;
                        }
                    }
                    if has_block {
                        if avail(b.len(), block_at, 4) < 4 || b[block_at] < 128 { return fail(10); }
                        let track = b[block_at] & 127;
                        let rel = i16::from_be_bytes([b[block_at + 1], b[block_at + 2]]);
                        let mut time = tc + i64::from(rel);
                        if time < 0 { time = 0; }
                        if time > max_time { max_time = time; }
                        let mut key = !referenced;
                        if c.id == id_simple_block() { key = b[block_at + 3] >= 128; }
                        if key && (video_track < 0 || i64::from(track) == video_track) && time - last_cue >= gap {
                            if out.len() > 1099511627772 { return fail(16); }
                            out.push(time);
                            out.push(i64::from(track));
                            out.push((at - seg_data) as i64);
                            out.push((p - data_start) as i64);
                            last_cue = time;
                        }
                    }
                }
                p = next;
            }
            at = cluster_end;
            if h.size < 0 { at = p; }
        }
    }
    out[1] = max_time;
    return out;
}

fn size_width(n: i64, width: usize) -> usize {
    if width != 0 { return width; }
    if n < 127 { return 1; }
    if n < 16383 { return 2; }
    if n < 2097151 { return 3; }
    if n < 268435455 { return 4; }
    if n < 34359738367 { return 5; }
    if n < 4398046511103 { return 6; }
    if n < 562949953421311 { return 7; }
    return 8;
}

fn put_fixed(mut out: Vec<u8>, value: i64, width: usize, marker: u8) -> Vec<u8> {
    let mut i = width;
    let mut first = marker;
    while i > 0 {
        i = i - 1;
        out.push(((value >> (8 * i)) as u8) | first);
        first = 0;
    }
    return out;
}

fn put_size(out: Vec<u8>, n: i64, width: usize) -> Vec<u8> {
    let w = size_width(n, width);
    return put_fixed(out, n, w, 128_u8 >> (w - 1));
}

pub fn size_bytes(n: i64, width: usize) -> Vec<u8> {
    let w = size_width(n, width);
    let out = Vec::with_capacity(w);
    return put_fixed(out, n, w, 128_u8 >> (w - 1));
}

fn id_width(id: i64) -> usize {
    if id > 16777215 { return 4; }
    if id > 65535 { return 3; }
    if id > 255 { return 2; }
    return 1;
}

fn put_element(mut out: Vec<u8>, id: i64, size: usize) -> Vec<u8> {
    out = put_fixed(out, id, id_width(id), 0);
    return put_size(out, size as i64, 0);
}

fn put_uint(mut out: Vec<u8>, id: i64, value: i64, width: usize) -> Vec<u8> {
    out = put_element(out, id, width);
    return put_fixed(out, value, width, 0);
}

fn put_cues(mut out: Vec<u8>, rows: &[i64], start: usize, shift: i64) -> Vec<u8> {
    let payload = ((rows.len() - start) / 4) * 29;
    out = put_element(out, id_cues(), payload);
    let mut i = start;
    while i + 4 <= rows.len() {
        out = put_element(out, id_cue_point(), 27);
        out = put_uint(out, id_cue_time(), rows[i], 4);
        out = put_element(out, id_cue_track_positions(), 19);
        out = put_uint(out, id_cue_track(), rows[i + 1], 1);
        out = put_uint(out, id_cue_cluster_pos(), rows[i + 2].wrapping_add(shift), 8);
        out = put_uint(out, id_cue_rel_pos(), rows[i + 3], 4);
        i = i + 4;
    }
    return out;
}

pub fn build_cues(rows: &[i64], shift: i64) -> Vec<u8> {
    let size = (rows.len() / 4) * 29;
    let out = Vec::with_capacity(4 + size_width(size as i64, 0) + size);
    return put_cues(out, rows, 0, shift);
}

fn put_seek(mut out: Vec<u8>, id: i64, pos: usize) -> Vec<u8> {
    out = put_element(out, id_seek(), 18);
    out = put_uint(out, id_seek_id(), id, 4);
    return put_uint(out, id_seek_pos(), pos as i64, 8);
}

// Successful plan: status, Segment start, first Cluster, Segment end, max time,
// Segment data start, Info slot, Tracks slot, range count, range triples, cue rows.
// A range triple is (start, end, filtered Info size), with -1 for a raw range.
pub fn head_plan(b: &[u8]) -> Vec<i64> {
    let ebml = ebml_header(b, 0);
    if ebml.status != 0 || ebml.size < 0 { return fail(11); }
    let seg_start = ebml.hdr + ebml.size as usize;
    let seg = ebml_header(b, seg_start);
    if seg.status != 0 || seg.id != id_segment() { return fail(11); }
    let seg_data = seg_start + seg.hdr;
    let mut seg_end = b.len();
    if seg.size >= 0 {
        if seg_data + seg.size as usize > b.len() { return fail(11); }
        seg_end = seg_data + seg.size as usize;
    }
    let mut plan = Vec::with_capacity(15);
    let mut k = 0;
    while k < 9 {
        plan.push(0);
        k = k + 1;
    }
    let mut info_slot = -1;
    let mut tracks_slot = -1;
    let mut count = 0;
    let mut scale = 1000000;
    let mut video_track = -1;
    let mut at = seg_data;
    while at < seg_end {
        let h = ebml_header(b, at);
        if h.status != 0 { return fail(h.status); }
        if h.id == id_cluster() { break; }
        if h.size < 0 || h.size > 1048576 { return fail(12); }
        if h.id == id_cues() || h.id == id_seek_head() { return fail(4); }
        let data = at + h.hdr;
        let next = data + h.size as usize;
        if next > b.len() { return fail(12); }
        let mut info_size = -1;
        if h.id == id_info() {
            if info_slot >= 0 { return fail(13); }
            info_slot = count;
            info_size = 0;
            let mut p = data;
            while p < next {
                let sub = slice_header(b, p, next);
                if sub.status != 0 { return fail(12); }
                let payload = p + sub.hdr;
                let sub_end = payload + sub.size as usize;
                if sub.id == id_timecode_scale() {
                    let value = uint_of(b, payload, sub_end);
                    if value != 0 { scale = value; }
                }
                if sub.id != id_duration() { info_size = info_size + (sub_end - p) as i64; }
                p = sub_end;
            }
        } else if h.id == id_tracks() {
            tracks_slot = count;
            video_track = find_video_track(b, at, next, h.hdr);
            if video_track == -2 { return fail(12); }
        }
        if h.id != id_void_el() {
            if plan.len() > 1099511627773 { return fail(16); }
            plan.push(at as i64);
            plan.push(next as i64);
            plan.push(info_size);
            count = count + 1;
        }
        at = next;
    }
    if at >= seg_end || info_slot < 0 || tracks_slot < 0 { return fail(14); }
    let scan = scan_clusters(b, at, seg_end, seg_data, video_track, cue_gap(scale));
    if scan[0] != 0 { return scan; }
    if scan.len() < 6 { return fail(15); }
    if plan.len() + scan.len() - 2 > 1099511627776 { return fail(16); }
    plan[1] = seg_start as i64;
    plan[2] = at as i64;
    plan[3] = seg_end as i64;
    plan[4] = scan[1];
    plan[5] = seg_data as i64;
    plan[6] = info_slot;
    plan[7] = tracks_slot;
    plan[8] = count;
    let mut i = 2;
    while i < scan.len() {
        plan.push(scan[i]);
        i = i + 1;
    }
    return plan;
}

fn put_range(mut out: Vec<u8>, b: &[u8], start: usize, end: usize) -> Vec<u8> {
    let mut i = start;
    while i < end {
        out.push(b[i]);
        i = i + 1;
    }
    return out;
}

pub fn layout(b: &[u8], plan: &[i64], duration: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if plan.len() < 9 || plan[0] != 0 { return out; }
    let count = plan[8];
    if count < 2 || count > ((plan.len() - 9) / 3) as i64 { return out; }
    let rows = 9 + 3 * count as usize;
    if plan.len() - rows < 4 || (plan.len() - rows) % 4 != 0 { return out; }
    let info = plan[6];
    let tracks = plan[7];
    let first = plan[2];
    let seg_data = plan[5];
    if info < 0 || info >= count || tracks < 0 || tracks >= count || info == tracks
        || seg_data < 0 || first < seg_data || first > b.len() as i64 { return out; }
    let mut pos = 68;
    let mut info_pos = 0;
    let mut tracks_pos = 0;
    let mut i = 9;
    while i < rows {
        let start = plan[i];
        let end = plan[i + 1];
        let size = plan[i + 2];
        let slot = ((i - 9) / 3) as i64;
        if start < 0 || start > end || end > first { return out; }
        if slot == info {
            if size < 0 || size > end - start { return out; }
            info_pos = pos;
            pos = pos + 4 + size_width(size + 11, 0) + size as usize + 11;
        } else {
            if slot == tracks { tracks_pos = pos; }
            pos = pos + (end - start) as usize;
        }
        if pos > (1_usize << 40) { return out; }
        i = i + 3;
    }
    let cues_size = ((plan.len() - rows) / 4) * 29;
    let head_size = pos + 4 + size_width(cues_size as i64, 0) + cues_size;
    if 12 + head_size > (1_usize << 40) { return out; }
    let shift = head_size as i64 - (first - seg_data);
    out.reserve(12 + head_size);
    out = put_fixed(out, id_segment(), 4, 0);
    out = put_size(out, 72057594037927935, 8);
    out = put_element(out, id_seek_head(), 63);
    out = put_seek(out, id_info(), info_pos);
    out = put_seek(out, id_tracks(), tracks_pos);
    out = put_seek(out, id_cues(), pos);
    i = 9;
    while i < rows {
        let lo = plan[i];
        let hi = plan[i + 1];
        if lo < 0 || lo > hi || hi > b.len() as i64 { return Vec::new(); }
        let start = lo as usize;
        let end = hi as usize;
        if ((i - 9) / 3) as i64 == info {
            let h = slice_header(b, start, end);
            if h.status != 0 { return Vec::new(); }
            let size = plan[i + 2];
            if size < 0 || size > (end - start) as i64 { return Vec::new(); }
            out = put_element(out, id_info(), (size + 11) as usize);
            let mut p = start + h.hdr;
            while p < end {
                let child = slice_header(b, p, end);
                if child.status != 0 { return Vec::new(); }
                let next = p + child.hdr + child.size as usize;
                if child.id != id_duration() { out = put_range(out, b, p, next); }
                p = next;
            }
            out = put_element(out, id_duration(), 8);
            out = put_range(out, duration, 0, 8);
        } else {
            out = put_range(out, b, start, end);
        }
        i = i + 3;
    }
    if out.len() != 12 + pos { return Vec::new(); }
    out = put_cues(out, plan, rows, shift);
    return out;
}
