fn main() {
    let mut v: Vec<u8> = Vec::with_capacity(16);
    v.extend_from_slice(b"abc");
    println!("{}", sol::split(v.clone(), 2));
    sol::split(Vec::new(), 0);
}
