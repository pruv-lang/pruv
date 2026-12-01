fn main() {
    println!("{}", sol::count_chars("a\u{e9}\u{20ac}\u{1f600}"));
    println!("{}", sol::count_a("banana"));
    println!("{}", sol::copy_text("x\u{e9}y\u{1f600}"));
    println!("{}", sol::count_chars(""));
}
