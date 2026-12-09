fn main() {
    let o = |id: &str, tag: &str, n: i64, note: Option<&str>| sol::Outer { id: String::from(id), mid: sol::Mid { leaf: sol::Leaf { tag: String::from(tag), n }, note: note.map(String::from) } };
    let v = vec![o("a", "xy", 3, None), o("b", "\u{e9}", 40, Some("q"))];
    println!("{} {}", sol::deep(&v), sol::run());
}
