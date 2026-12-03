fn main() {
    let n: i64 = std::env::args().count() as i64 - 2;
    println!("{}", sol::cut(n));
}
