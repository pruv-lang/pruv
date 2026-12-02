fn main() {
    for k in [0i64, 1, 2, 3] {
        println!("{}", sol::run(std::hint::black_box(k)));
    }
}
