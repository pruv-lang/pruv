fn main() {
    let a: Option<Vec<u16>> = Some("high".encode_utf16().collect());
    let b: Option<Vec<u16>> = Some(Vec::new());
    let c: Option<Vec<u16>> = Some(vec![0x61u16; 41]);
    let d: Option<Vec<u16>> = Some(vec![0xd800u16; 40]);
    println!("{} {} {} {} {}", sol::valid_effort(&a), sol::valid_effort(&b), sol::valid_effort(&c), sol::valid_effort(&d), sol::valid_effort(&None));
}
