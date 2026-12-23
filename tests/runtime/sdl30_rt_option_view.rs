fn main() {
    for (s, some) in [("", true), ("abc", true), ("\u{e9}x", true), ("zz", false)] {
        assert!(sol::drain_twice(s));
        let (a, b, c) = if some {
            (s.len() as i64, s.as_bytes().first().map_or(0, |&x| x as i64), s.len() as i64 + 7)
        } else {
            (-1, -2, 7)
        };
        assert_eq!(sol::probe(std::hint::black_box(s), some), a * 1000000 + b * 1000 + c, "{s:?} {some}");
    }
    println!("option view ok");
}
