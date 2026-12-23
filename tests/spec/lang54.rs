fn check(b: &[u8]) {
    let expected = std::str::from_utf8(b).ok();
    let got = sol::decode(b);
    assert_eq!(got, expected);
    if let Some(t) = got { assert_eq!(t.as_ptr(), b.as_ptr()); }
    for n in [0, b.len()/2, b.len(), b.len()+1] {
        let tail = sol::suffix(b, n as i64);
        assert_eq!(tail, b.get(n..));
        if let Some(v) = tail { assert_eq!(v.as_ptr(), b[n..].as_ptr()); }
    }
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
    // Split constrained sequences at vector boundaries, including the first
    // block after an ASCII run. Check every truncation and a following run.
    for pad in [0, 1, 13, 14, 15, 16, 29, 30, 31, 61, 62, 63, 64, 79, 127] {
        for seq in [
            b"\xc2\x80".as_slice(), b"\xe0\xa0\x80", b"\xed\x9f\xbf",
            b"\xf0\x90\x80\x80", b"\xf4\x8f\xbf\xbf", b"\xc1\xbf",
            b"\xe0\x9f\xbf", b"\xed\xa0\x80", b"\xf0\x8f\xbf\xbf",
            b"\xf4\x90\x80\x80", b"\xf5\x80\x80\x80", b"\xf0\x90\x80!",
        ] {
            let mut bytes = vec![b'a'; pad + 1];
            bytes.extend_from_slice(seq);
            for end in pad + 2..=bytes.len() { check(&bytes[1..end]); }
            bytes.extend_from_slice("한🙂".repeat(10).as_bytes());
            check(&bytes[1..]);
        }
    }
    check(&[0xff; 129]);
    check("한🙂".repeat(32).as_bytes());
    for (pad, seq) in [(128, b"\x80".as_slice()), (14, b"\xe1\x80\xc2\xa2"), (15, b"\xe1"), (0, b"\xc3\xa9")] {
        let mut bytes = vec![b'a'; pad];
        bytes.extend_from_slice(seq);
        bytes.extend_from_slice(&[b'a'; 160]);
        check(&bytes);
    }
    // Resume the wide ASCII scan, skip one block, then reject a surrogate.
    let mut resumed = vec![b'a'; 160];
    resumed[..2].copy_from_slice("é".as_bytes());
    resumed[96..99].copy_from_slice(b"\xed\xa0\x80");
    check(&resumed);
    for b in [b"".as_slice(), b"\0", b"a\0b", b"\xc0\x80", b"\xed\xa0\x80", b"\xf4\x90\x80\x80",
              b"\xe2\x82", b"\xf0\x90\x80", b"\xe2(\xa1", "한🦀".as_bytes(), "\u{10ffff}".as_bytes()] {
        check(b);
    }
    for i in 0..=255 {
        check(&[i]);
        for j in 0..=255 {
            let bytes = [i, j, 0x80, b'X', 0xf0, 0x90, i, j, 0xed, 0xa0, 0x80];
            assert_eq!(sol::lossy(&bytes).as_str(), String::from_utf8_lossy(&bytes));
        }
    }
    let weight = || sol::Weight { value: 0.5, tag: Some(usize::MAX) };
    assert!(sol::agrees(&[0.5], Some(0.5), weight()));
    assert!(!sol::agrees(&[0.5], Some(-0.5), weight()));
    assert!(sol::agrees(&[], None, weight()));
    assert_eq!(sol::split_mark(&[], None), -1);
    assert_eq!(sol::split_mark(&[f64::NAN], Some(f64::NAN)), 0);
    assert_eq!(sol::split_mark(&[0.5], Some(0.5)), 1);
    assert_eq!(sol::offset_or_end(Some(usize::MAX), &[]), usize::MAX);
    assert_eq!(sol::offset_or_end(None, &[1.0, 2.0]), 2);
    assert_eq!(sol::selected(&[], None), -1.0);
    assert_eq!(sol::selected(&[3.0], Some(usize::MAX)), -2.0);
    assert_eq!(sol::selected(&[1.0, 3.5], Some(1)), 3.5);
    assert_eq!(sol::previous(None, 42.0), 42.0);
    assert_eq!(sol::previous(Some(-0.0), 42.0).to_bits(), (-0.0f64).to_bits());
    assert!(sol::previous(Some(f64::NAN), 42.0).is_nan());
    assert!(sol::present_three(Some("한"), Some("한"), Some("한")));
    assert!(!sol::present_three(Some(""), None, Some("")));
    let a = String::from("same");
    let b = a.clone();
    assert_eq!(sol::pick_view(&a, &b, true).unwrap().as_ptr(), a.as_ptr());
    assert_eq!(sol::pick_view(&a, &b, false).unwrap().as_ptr(), b.as_ptr());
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
