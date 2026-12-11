pub fn down(index: usize, count: usize) -> usize {
    let last = count - 1;
    if index < last {
        index + 1
    } else {
        last
    }
}

pub fn up(index: usize) -> usize {
    if index == 0 {
        0
    } else {
        index - 1
    }
}
