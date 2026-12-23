fn main() {
    let a: Vec<u16> = "high".encode_utf16().collect();
    let b: Vec<u16> = Vec::new();
    let c: Vec<u16> = vec![0x61u16; 41];
    let d: Vec<u16> = vec![0xd800u16; 40];
    println!("{} {} {} {} {}", sol::valid_effort(Some(&a)), sol::valid_effort(Some(&b)), sol::valid_effort(Some(&c)), sol::valid_effort(Some(&d)), sol::valid_effort(None));
}
