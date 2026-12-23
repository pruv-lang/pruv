fn main() {
    println!("{} {}", sol::first(true, 5), sol::first(false, 5));
    println!("{} {}", sol::step(4, &[true, false, true]), sol::step(-2, &[]));
}
