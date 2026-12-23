fn main() {
    println!("{}", sol::run(std::hint::black_box(2), std::hint::black_box(1), std::hint::black_box(3)));
    println!("{}", sol::run(std::hint::black_box(0), std::hint::black_box(0), std::hint::black_box(0)));
    println!("{}", sol::run(std::hint::black_box(5), std::hint::black_box(0), std::hint::black_box(5)));
}
