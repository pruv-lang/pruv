pub fn expected_chunk_length(data: &str) -> usize {
    let units = data.encode_utf16().count();
    let groups = (units + 3) / 4;
    let padding = if data.ends_with("==") {
        2
    } else if data.ends_with('=') {
        1
    } else {
        0
    };
    groups * 3 - padding
}
