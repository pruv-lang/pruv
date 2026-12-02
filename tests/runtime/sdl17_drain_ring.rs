fn main() {
    for (a, b) in [(0, 3), (5, 7), (2, 6), (1, 2), (0, 8), (3, 3)] {
        println!("{}", sol::run(std::hint::black_box(a), std::hint::black_box(b)));
    }
}
