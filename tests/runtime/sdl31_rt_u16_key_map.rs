fn main() {
    for (n, x, y) in [(0i64, 7i64, 9i64), (3, 7, 7), (3, 7, 9), (5, 65535, 0), (100, 1, 2)] {
        let a = if n == 0 || x == y { 5 } else { 3 };
        assert_eq!(sol::probe(std::hint::black_box(n), x, y), a * 10000 + 7 * 1000 + 1, "{n} {x} {y}");
    }
    println!("u16 key map ok");
}
