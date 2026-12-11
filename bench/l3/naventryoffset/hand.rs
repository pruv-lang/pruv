pub fn seek_target(requested: usize, base: usize, retained: usize) -> usize {
    let end = base + retained;
    if requested < base {
        return base;
    }
    if requested > end {
        return end;
    }
    requested
}

pub fn entry_offset(number: usize, base: usize) -> usize {
    number - base
}
