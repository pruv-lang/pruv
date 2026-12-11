pub fn chunk_size(candidate: i64) -> i64 {
    if candidate == 0 {
        1_048_576
    } else if candidate < 65_536 {
        65_536
    } else if candidate > 8_388_608 {
        8_388_608
    } else {
        candidate
    }
}
