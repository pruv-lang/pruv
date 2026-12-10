fn main() {
    for x in [-1i64, 0, 255, 256] {
        println!("{}", sol::run(x));
    }
}
