fn main() {
    for k in 0..6 {
        println!("{}", sol::run(std::hint::black_box(k)));
    }
}
