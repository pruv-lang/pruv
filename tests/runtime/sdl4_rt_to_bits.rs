fn main() {
    for k in [0u32, 1, 7, 100] {
        println!("{} {}", sol::round_trip(std::hint::black_box(k)), sol::bits_of_half(k as i64));
    }
}
