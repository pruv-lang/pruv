fn main() {
    println!("{}", sol::copy_text(std::hint::black_box("x\u{e9}y\u{1f600}")));
    println!("{}", sol::copy_text(std::hint::black_box("")));
}
