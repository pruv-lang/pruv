fn main() {
    println!("{}", sol::up(std::hint::black_box(3u64), std::hint::black_box(4)));
    println!("{}", sol::up(std::hint::black_box(255u64), std::hint::black_box(60)));
}
