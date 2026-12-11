pub fn advance_watermark(previous: i64, sequence: i64) -> i64 {
    if previous > sequence {
        previous
    } else {
        sequence
    }
}
