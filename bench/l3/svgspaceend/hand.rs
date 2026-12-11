pub fn is_svg_space(unit: u16) -> bool {
    (9..=13).contains(&unit)
        || unit == 32
        || unit == 160
        || unit == 5760
        || (8192..=8202).contains(&unit)
        || unit == 8232
        || unit == 8233
        || unit == 8239
        || unit == 8287
        || unit == 12288
        || unit == 65279
}

pub fn space_end(units: &[u16], start: usize) -> usize {
    let mut at = start;
    while at < units.len() && is_svg_space(units[at]) {
        at += 1;
    }
    at
}
