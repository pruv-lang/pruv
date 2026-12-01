fn main() {
    println!("{}", sol::f(std::hint::black_box(3)));
    println!("{}", sol::f(std::hint::black_box(-1)));
}
