// The caller resolves the JavaScript input to an integral request before opening the file.
pub fn tail_want(request: i64) -> usize {
    let clamped = if request < 1 {
        1
    } else if request > 1_048_576 {
        1_048_576
    } else {
        request
    };
    clamped as usize
}

// The open file may have shrunk since stat. The request still follows the stat size.
pub fn tail_length(size: usize, want: usize) -> usize {
    if size <= want { size } else { want }
}
