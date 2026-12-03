fn main() {
    for s in ["", "a", "abc", "\u{e9}t\u{e9}", "\u{4e2d}\u{6587}", "\u{1f600}x\u{10ffff}", "a\u{10000}\u{ffff}\u{d7ff}\u{e000}"] {
        let units: Vec<u16> = s.encode_utf16().collect();
        assert_eq!(sol::units(std::hint::black_box(s)), units.len() as i64, "{s:?}");
        let want = units.iter().fold(0i64, |t, &u| (t * 31 + u as i64) % 1000003);
        assert_eq!(sol::fold_owned(s), want, "{s:?}");
        let bmp: i64 = units.iter().filter(|&&u| !(0xD800..=0xDFFF).contains(&u)).map(|&u| u as i64).sum();
        assert_eq!(sol::bmp_sum(s), bmp, "{s:?}");
        assert_eq!(sol::outer_continue(s), units.len() as i64, "{s:?}");
        let upto = units.iter().position(|&u| u == 120).map_or(units.len(), |i| i + 1);
        assert_eq!(sol::until_x(s), upto as i64, "{s:?}");
    }
    println!("encode_utf16 ok");
}
