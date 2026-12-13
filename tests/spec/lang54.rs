fn check(b: &[u8]) {
    let expected = std::str::from_utf8(b).ok();
    assert_eq!(sol::checked_len(b), expected.map_or(-1, |s| s.len() as i64));
    let view = sol::decoded(b);
    assert_eq!(view, expected.unwrap_or(""));
    if expected.is_some() { assert_eq!(view.as_ptr(), b.as_ptr()); }
    let lossy = String::from_utf8_lossy(b);
    assert_eq!(sol::lossy(b).as_str(), lossy);
    assert_eq!(sol::lossy_call(b).as_str(), lossy);
    assert_eq!(sol::lossy_copy(b).as_str(), lossy);
    assert_eq!(sol::lossy_count(b), lossy.chars().count());
    assert_eq!(sol::decoded_count(b), expected.map_or(0, |t| t.chars().count()));
    if expected.is_some() { assert_eq!(sol::bytes_again(b).as_ptr(), b.as_ptr()); }
    let mut framed = vec![0xff];
    framed.extend_from_slice(b);
    let tail = sol::tail(&framed);
    assert_eq!(tail, view);
    if expected.is_some() { assert_eq!(tail.as_ptr(), framed[1..].as_ptr()); }
}

fn main() {
    for b in [b"".as_slice(), b"\0", b"a\0b", b"\xc0\x80", b"\xed\xa0\x80", b"\xf4\x90\x80\x80",
              b"\xe2\x82", b"\xf0\x90\x80", b"\xe2(\xa1", "한🦀".as_bytes(), "\u{10ffff}".as_bytes()] {
        check(b);
    }
    for i in 0..=255 { check(&[i]); }
    for n in 0..65 {
        let mut b = vec![b'a'; n];
        check(&b);
        b.push(0xff);
        check(&b);
    }
    assert_eq!(sol::static_empty(), 0);
    assert!(sol::none16(&[0x1234]).is_empty());
    let data = vec![0u8; 3];
    check(&data[2..2]);
    assert_eq!(sol::reuse(), 5);
    for text in ["", "a", "a\0한🦀", "e\u{301}", "abc한abc"] {
        assert_eq!(sol::round_trip(text).as_ptr(), text.as_ptr());
        assert_eq!(sol::round_trip(text), text);
        let end = sol::end_view(text);
        assert!(end.is_empty());
        assert_eq!(end.as_ptr(), text[text.len()..].as_ptr());
        assert_eq!(sol::scalar_count(text), text.chars().count());
        assert_eq!(sol::optional(Some(text)), text.chars().count() as i64);
        for start in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
            for pat in ["", "a", "한", "abc", "bcd"] {
                assert_eq!(sol::find_after(text, start as i64, pat), text[start..].find(pat));
            }
        }
    }
    assert_eq!(sol::optional(None), -1);
    for (s, i) in [("🦀한", 4), ("!Ⅳ", 1), ("!²", 1), ("\u{345}", -1), ("!٢", 1)] {
        assert_eq!(sol::first_word(s), i);
    }
    for n in [0, 1, 2, u64::MAX] {
        for cap in [0, 1, 3, u64::MAX] { assert_eq!(sol::clamp_count(n, cap), n.max(1).min(cap)); }
    }
    println!("ok");
}
