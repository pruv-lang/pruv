fn main() {
    println!("{}", sol::copy_len("a\u{e9}\u{20ac}\u{1f600}"));
    println!("{}", sol::copy_len(""));
}
