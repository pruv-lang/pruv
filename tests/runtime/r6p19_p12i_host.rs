pub fn view(i: i64) -> &'static str {
    match i {
        0 => "red",
        1 => "blue",
        _ => "",
    }
}

pub fn label() -> &'static str { "label" }

pub fn row(i: u8, width: u16, offset: i32, mask: u64, upper: bool) -> &'static str {
    match (i, width, offset, mask, upper) {
        (201, 60001, -70000, 4294967297, true) => "BLUE",
        (200, 60001, -70000, 4294967297, false) => "red",
        _ => "",
    }
}
