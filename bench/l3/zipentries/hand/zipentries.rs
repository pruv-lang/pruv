fn eocd_signature() -> i64 { return 101010256; }
fn central_signature() -> i64 { return 33639248; }
fn local_signature() -> i64 { return 67324752; }
fn descriptor_signature() -> i64 { return 134695760; }
fn eocd_size() -> usize { return 22; }
fn max_eocd_search() -> usize { return 65557; }
fn central_fixed() -> usize { return 46; }
fn local_fixed() -> usize { return 30; }
fn max_link_target() -> i64 { return 1024; }
fn max_link_data() -> i64 { return 2048; }
fn extra_unix() -> i64 { return 22613; }
fn extra_time() -> i64 { return 21589; }
fn extra_uid_gid() -> i64 { return 30837; }

fn u16_at(data: &[u8], pos: usize) -> i64 {
    return i64::from(data[pos]) + 256 * i64::from(data[pos + 1]);
}

fn u32_at(data: &[u8], pos: usize) -> i64 {
    return u16_at(data, pos) + 65536 * u16_at(data, pos + 2);
}

fn valid_utf8(data: &[u8], start: usize, end: usize) -> bool {
    let mut pos = start;
    while pos < end {
        let first = data[pos];
        if first < 128 {
            pos += 1;
            continue;
        }
        if first < 194 || first > 244 || end - pos < 2 { return false; }
        let second = data[pos + 1];
        if second < 128 || second > 191 { return false; }
        if first < 224 {
            pos += 2;
            continue;
        }
        if (first == 224 && second < 160) || (first == 237 && second > 159)
            || (first == 240 && second < 144) || (first == 244 && second > 143)
            || end - pos < 3 { return false; }
        let third = data[pos + 2];
        if third < 128 || third > 191 { return false; }
        if first < 240 {
            pos += 3;
            continue;
        }
        if end - pos < 4 { return false; }
        let fourth = data[pos + 3];
        if fourth < 128 || fourth > 191 { return false; }
        pos += 4;
    }
    return true;
}

pub fn check_extra(data: &[u8], start: usize, end: usize) -> i64 {
    let mut pos = start;
    while pos < end {
        if end - pos < 4 { return 1; }
        let id = u16_at(data, pos);
        let size = u16_at(data, pos + 2);
        if size as usize > end - pos - 4 { return 1; }
        pos += 4 + size as usize;
        if id != extra_unix() && id != extra_time() && id != extra_uid_gid() { return 3; }
    }
    return 0;
}

pub fn find_end_record(data: &[u8]) -> i64 {
    let size = data.len();
    if size < eocd_size() { return -1; }
    let mut length = size;
    if length > max_eocd_search() { length = max_eocd_search(); }
    let start = size - length;
    let mut pos = size - eocd_size();
    while pos >= start {
        if u32_at(data, pos) == eocd_signature() {
            let comment = u16_at(data, pos + 20);
            if eocd_size() + comment as usize == size - pos {
                if comment != 0 { return -1; }
                return pos as i64;
            }
        }
        if pos == start { break; }
        pos -= 1;
    }
    return -1;
}

pub fn link_check(raw: &[u8], original_size: i64) -> i64 {
    if raw.len() as i64 != original_size || !valid_utf8(raw, 0, raw.len()) { return 7; }
    return 0;
}

fn names_equal(data: &[u8], a: usize, b: usize, length: usize) -> bool {
    let mut i = 0;
    while i < length {
        if data[a + i] != data[b + i] { return false; }
        i += 1;
    }
    return true;
}

fn descriptor_matches(data: &[u8], base: usize, crc: i64, compressed: i64, original: i64) -> bool {
    return u32_at(data, base) == crc && u32_at(data, base + 4) == compressed
        && u32_at(data, base + 8) == original;
}

fn entry_kind(host: u8, external: i64, slashed: bool) -> i64 {
    let mut kind = 0;
    if slashed { kind = 1; }
    let upper = external / 65536;
    if host == 3 {
        let mode = upper / 4096;
        if mode == 10 { kind = 2; }
        else if mode == 4 { kind = 1; }
        else if mode == 8 { kind = 0; }
        else if mode != 0 { return -1; }
    } else if upper != 0 { return -1; }
    if (kind == 1) != slashed { return -1; }
    return kind;
}

fn span_end(data: &[u8], local: usize, data_start: usize, central: usize, flags: i64, crc: i64, compressed: i64, original: i64) -> i64 {
    let mut data_end = data_start + compressed as usize;
    if flags / 8 % 2 == 0 {
        if u32_at(data, local + 14) != crc || u32_at(data, local + 18) != compressed
            || u32_at(data, local + 22) != original {
            return -6;
        }
    } else {
        if data_end + 12 > central { return -1; }
        let signed = data_end + 16 <= central && u32_at(data, data_end) == descriptor_signature()
            && descriptor_matches(data, data_end + 4, crc, compressed, original);
        if signed { data_end += 16; }
        else {
            if !descriptor_matches(data, data_end, crc, compressed, original) { return -6; }
            data_end += 12;
        }
    }
    return data_end as i64;
}

fn entry_link_ok(data: &[u8], method: i64, compressed: i64, original: i64, data_start: usize, central: usize) -> bool {
    if original == 0 || original > max_link_target()
        || compressed > max_link_data() || data_start + compressed as usize > central {
        return false;
    }
    if method == 0 {
        if compressed != original || link_check(&data[data_start..data_start + compressed as usize], original) != 0 {
            return false;
        }
    } else if method != 8 { return false; }
    return true;
}

fn contiguous(mut starts: Vec<i64>, mut ends: Vec<i64>, limit: i64) -> bool {
    let n = starts.len();
    let mut width = 1;
    while width < n {
        let mut sorted_starts = Vec::with_capacity(n);
        let mut sorted_ends = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mut mid = lo + width;
            if mid > n { mid = n; }
            let mut hi = mid + width;
            if hi > n { hi = n; }
            let mut left = lo;
            let mut right = mid;
            while left < mid || right < hi {
                let mut index = right;
                if left < mid && (right == hi || starts[left] <= starts[right]) {
                    index = left;
                    left += 1;
                } else {
                    right += 1;
                }
                sorted_starts.push(starts[index]);
                sorted_ends.push(ends[index]);
            }
            lo = hi;
        }
        starts = sorted_starts;
        ends = sorted_ends;
        width *= 2;
    }
    let mut cursor = 0;
    let mut i = 0;
    while i < n {
        if starts[i] != cursor { return false; }
        cursor = ends[i];
        i += 1;
    }
    return cursor == limit;
}

fn status(code: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(4);
    out.push(code);
    out.push(0);
    out.push(0);
    out.push(0);
    return out;
}

fn append_column(mut out: Vec<i64>, column: &[i64]) -> Vec<i64> {
    let mut k = 0;
    while k < column.len() {
        out.push(column[k]);
        k += 1;
    }
    return out;
}

fn pack(code: i64, name_start: usize, name_end: usize, index: i64,
    name_starts: &[i64],
    name_ends: &[i64],
    kinds: &[i64],
    methods: &[i64],
    compressed_sizes: &[i64],
    original_sizes: &[i64],
    crcs: &[i64],
    local_offsets: &[i64],
    data_starts: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(4 + 9 * index as usize);
    out.push(code);
    out.push(name_start as i64);
    out.push(name_end as i64);
    out.push(index);
    out = append_column(out, name_starts);
    out = append_column(out, name_ends);
    out = append_column(out, kinds);
    out = append_column(out, methods);
    out = append_column(out, compressed_sizes);
    out = append_column(out, original_sizes);
    out = append_column(out, crcs);
    out = append_column(out, local_offsets);
    out = append_column(out, data_starts);
    return out;
}

pub fn read_entries(data: &[u8]) -> Vec<i64> {
    let end_record = find_end_record(data);
    if end_record < 0 { return status(1); }
    let end = end_record as usize;
    let count_here = u16_at(data, end + 8);
    let count = u16_at(data, end + 10);
    let central_size = u32_at(data, end + 12);
    let central_offset = u32_at(data, end + 16);
    if u16_at(data, end + 4) != 0 || u16_at(data, end + 6) != 0 || count_here != count {
        return status(2);
    }
    if count == 65535 || central_size == 4294967295 || central_offset == 4294967295 {
        return status(2);
    }
    if central_offset + central_size != end_record { return status(1); }
    let central = central_offset as usize;
    let capacity = count as usize;
    let mut name_starts = Vec::with_capacity(capacity);
    let mut name_ends = Vec::with_capacity(capacity);
    let mut kinds = Vec::with_capacity(capacity);
    let mut methods = Vec::with_capacity(capacity);
    let mut compressed_sizes = Vec::with_capacity(capacity);
    let mut original_sizes = Vec::with_capacity(capacity);
    let mut crcs = Vec::with_capacity(capacity);
    let mut local_offsets = Vec::with_capacity(capacity);
    let mut data_starts = Vec::with_capacity(capacity);
    let mut span_starts = Vec::with_capacity(capacity);
    let mut span_ends = Vec::with_capacity(capacity);
    let mut first_local = 4294967295;
    let mut pos = central;
    let mut index = 0;
    let mut code = 0;
    let mut name_start = 0;
    let mut name_end = 0;
    while index < count {
        if end - pos < central_fixed() || u32_at(data, pos) != central_signature() { code = 1; break; }
        let host = data[pos + 5];
        let flags = u16_at(data, pos + 8);
        let method = u16_at(data, pos + 10);
        let compressed = u32_at(data, pos + 20);
        let original = u32_at(data, pos + 24);
        let name_length = u16_at(data, pos + 28) as usize;
        let extra_length = u16_at(data, pos + 30) as usize;
        let comment = u16_at(data, pos + 32) as usize;
        let disk = u16_at(data, pos + 34);
        let external = u32_at(data, pos + 38);
        let offset = u32_at(data, pos + 42);
        if offset < first_local { first_local = offset; }
        let raw_start = pos + central_fixed();
        name_end = raw_start + name_length;
        let extra_end = name_end + extra_length;
        let next = extra_end + comment;
        if next > end { code = 1; break; }
        if disk != 0 { code = 2; break; }
        if compressed == 4294967295 || original == 4294967295 || offset == 4294967295 { code = 2; break; }
        if !valid_utf8(data, raw_start, name_end) { code = 1; break; }
        name_start = raw_start;
        if name_length >= 3 && data[raw_start] == 239 && data[raw_start + 1] == 187 && data[raw_start + 2] == 191 {
            name_start += 3;
        }
        if flags % 2 != 0 { code = 4; break; }
        code = check_extra(data, name_end, extra_end);
        if code != 0 { break; }
        let slashed = name_end > name_start && data[name_end - 1] == 47;
        let kind = entry_kind(host, external, slashed);
        if kind < 0 { code = 5; break; }
        let local = offset as usize;
        let local_name = local + local_fixed();
        if local_name > central { code = 1; break; }
        if u32_at(data, local) != local_signature() { code = 1; break; }
        let local_length = u16_at(data, local + 26) as usize;
        let local_extra = local_name + local_length;
        let data_start = local_extra + u16_at(data, local + 28) as usize;
        if data_start > central { code = 1; break; }
        if u16_at(data, local + 8) != method || u16_at(data, local + 6) != flags
            || local_length != name_length || !names_equal(data, local_name, raw_start, name_length) {
            code = 6;
            break;
        }
        code = check_extra(data, local_extra, data_start);
        if code != 0 { break; }
        let crc = u32_at(data, pos + 16);
        let data_end = span_end(data, local, data_start, central, flags, crc, compressed, original);
        if data_end < 0 { code = -data_end; break; }
        if kind == 2 && !entry_link_ok(data, method, compressed, original, data_start, central) {
            code = 7;
            break;
        }
        span_starts.push(offset);
        span_ends.push(data_end);
        name_starts.push(name_start as i64);
        name_ends.push(name_end as i64);
        kinds.push(kind);
        methods.push(method);
        compressed_sizes.push(compressed);
        original_sizes.push(original);
        crcs.push(crc);
        local_offsets.push(offset);
        data_starts.push(data_start as i64);
        pos = next;
        index += 1;
    }
    if code == 0 {
        if pos != end || (count > 0 && first_local != 0)
            || !contiguous(span_starts, span_ends, central_offset) { code = 1; }
    }
    if code < 3 {
        name_start = 0;
        name_end = 0;
    }
    return pack(code, name_start, name_end, index,
        &name_starts, &name_ends, &kinds, &methods, &compressed_sizes,
        &original_sizes, &crcs, &local_offsets, &data_starts);
}
