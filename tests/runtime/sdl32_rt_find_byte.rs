fn main() {
    use std::hint::black_box as bb;
    // (n, at, b, lo, hi) -> expected
    for (n, at, b, lo, hi, want) in [
        (1i64, 0i64, 0i64, 0i64, 0i64, 0i64), (1, 0, 0, 0, 1, 0), (10, 9, 10, 0, 10, 9), (10, 9, 10, 0, 9, 9),
        (10, 3, 254, 4, 10, 10), (10, 3, 254, 3, 3, 3), (100000, 99999, 10, 0, 100000, 99999),
        (100000, 70001, 0, 17, 99990, 70001), (100000, 5, 200, 6, 100000, 100000), (64, 33, 7, 33, 34, 33),
    ] {
        assert_eq!(sol::probe(bb(n), at, b, lo, hi), want, "{n} {at} {b} {lo} {hi}");
    }
    for (lo, want) in [(0i64, 2i64), (2, 2), (3, 5), (6, 8), (9, 9)] {
        assert_eq!(sol::text(bb(lo)), want, "{lo}");
    }
    println!("find byte ok");
}
