// The caller has already returned on an empty row list.
pub fn roving_index(rows: usize, requested: i64) -> usize {
    let last = (rows - 1) as i64;
    let selected = if requested < 0 {
        0
    } else if requested > last {
        last
    } else {
        requested
    };
    selected as usize
}
