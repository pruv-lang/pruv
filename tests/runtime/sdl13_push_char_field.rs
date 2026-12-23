fn main() {
    println!("{}", sol::run(std::hint::black_box("ab\u{e9}\u{1f600}")));
    println!("{}", sol::run(std::hint::black_box("")));
}
