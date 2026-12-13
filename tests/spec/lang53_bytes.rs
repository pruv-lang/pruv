fn main() {
    let large: Vec<u8> = (0..4000u16).flat_map(|i| [255, (i / 200 + 1) as u8, (i % 200 + 1) as u8, 0]).collect();
    let cases: &[&[u8]] = &[b"", b"\0", b"a\0b\0a", b"\xff\0\x80\0\0", b"a", b"\xff", &large];
    for &a in cases {
        for sep in [0, 128, 255] {
            assert_eq!(sol::pieces(a, sep), a.split(|&b| b == sep).count() as i64);
        }
        for &b in cases {
            let other = b.to_vec();
            let expected: std::collections::HashSet<_> = a.split(|&v| v == 0).chain(b.split(|&v| v == 0)).collect();
            assert_eq!(sol::reserved(a, &other), expected.len() as i64);
            assert_eq!(sol::probe(a, &other), if a == b { 255 } else { 17 });
            if !a.is_empty() {
                assert_eq!(sol::prefix(a, &other), &a[..a.len()-1] == b);
            }
        }
    }
    let text = "\0\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}한🦀";
    for (i, c) in text.char_indices() {
        assert_eq!(sol::widths(&text[i..]), 10 * c.len_utf8() + c.len_utf16());
    }
    for limit in 0..=text.len() {
        let mut left = limit;
        let mut cut = text.len();
        for (i, c) in text.char_indices() {
            if c.len_utf16() > left { cut = i; break; }
            left -= c.len_utf16();
        }
        assert_eq!(sol::cut(text, limit), cut as i64);
    }
    assert!(sol::mutable_sets(-1, "a\0한"));
    assert!(sol::local_keys());
    assert!(sol::retained(&[255]));
    assert!(sol::equal(&[255, 1], &[255, 2, 3]));
    assert_eq!(sol::position("a", 100), 100);
    println!("ok");
}
