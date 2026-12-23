fn main() {
    println!("{}", sol::run(std::hint::black_box(0)));
    println!("{}", sol::run(std::hint::black_box(2)));
    println!("{}", sol::run(std::hint::black_box(1000)));
}
