fn main() {
    let owned = String::from("hello");
    let c: &str = sol::clip(&owned, 3);
    let bytes: Vec<u8> = "héllo".as_bytes().to_vec();
    let h: &[u8] = sol::head(&bytes, 2);
    let t: &str = sol::text(&bytes, 3);
    println!("{} {:?} {}", c, h, t);
    println!("{} {} {}", sol::pick("a", "b", true), sol::pick("a", "b", false), sol::lit("q"));
}
