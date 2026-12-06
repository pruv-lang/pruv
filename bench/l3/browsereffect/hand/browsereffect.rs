pub fn tab_id_ok(text: &str) -> bool
{
    let bytes: &[u8] = text.as_bytes();
    let size: usize = bytes.len();
    if size == 0 || size > 64 { return false; }
    let mut i: usize = 0;
    while i < size
    {
        let byte: u8 = bytes[i];
        if !((48 <= byte && byte <= 57) || (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122) || byte == 95 || byte == 45) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn effect_target(has_tab: bool, tab_id: &str) -> i64
{
    if !has_tab { return 0; }
    if tab_id_ok(tab_id) { return 2; }
    return 1;
}

pub fn effect_result(kind: i64, outcome: i64, acted: bool) -> i64
{
    if kind != 3 { return 2; }
    if outcome == 0 || outcome == 1 { return 0; }
    if acted {
        if outcome == 2 || outcome == 3 { return 0; }
        return 2;
    }
    if outcome == 4 || outcome == 9 { return 2; }
    return 1;
}

pub fn step_image_allowed(steps: usize, dropped: usize, images: usize, pending: usize) -> bool
{
    // Lair's step and image limits are 200 and 60. Subtraction after
    // checking the base count avoids overflowing sums.
    if steps >= 200 || dropped >= 200 - steps { return false; }
    if images >= 60 { return false; }
    return pending < 60 - images;
}
