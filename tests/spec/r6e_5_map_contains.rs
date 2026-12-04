fn main() {
    let mut m = std::collections::HashMap::new();
    m.insert(String::from("a"), 1i64);
    println!("{} {} {}", sol::run(), sol::has_text(&m, "a"), sol::has_text(&m, "b"));
}
