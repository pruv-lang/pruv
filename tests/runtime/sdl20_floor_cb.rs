fn main() {
    for k in [0i64, 1, 2, 3, 4, 5, 6, 9] {
        println!("{}", sol::run(std::hint::black_box(k)));
    }
}
