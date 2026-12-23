fn main() {
    let encode: fn(&[u8], &str) -> Vec<u8> = sol::encode_like;
    let cases: &[(&[u8], &str, &str)] = &[
        (b"", "", ""),
        (b"\r\n", "", ""),
        (b"\xef\xbb\xbf", "", "\u{feff}"),
        (b"\xef\xbb\xbf\r\n", "", "\u{feff}"),
        (b"\xef\xbb", "plain", "plain"),
        (b"\xef\xbb\xbe\r\n", "\n", "\r\n"),
        (b"\xef\xbb\xbfabc", "a\nb", "\u{feff}a\nb"),
        (b"\xef\xbb\xbf\n", "\u{feff}\n", "\u{feff}\u{feff}\n"),
        (b"\n", "\r\n\n", "\r\n\n"),
        (b"\r\n", "\n\n\r\n\r", "\r\n\r\n\r\n\r"),
        (b"\xef\xbb\xbf\r\n", "한\n🦀\r\nx\n", "\u{feff}한\r\n🦀\r\nx\r\n"),
        (b"\r\n\n", "a\nb", "a\nb"),
        (b"\r\r\n", "a\nb", "a\nb"),
        (b"\xef\xbb\xbf\xff\r\n", "\n", "\u{feff}\n"),
        (b"\0\r\n", "\n", "\n"),
        (b"\r\n", "a\0b\nc", "a\0b\r\nc"),
    ];
    for &(before, text, expected) in cases {
        let bytes = encode(before, text);
        assert_eq!(bytes, expected.as_bytes(), "{before:?} {text:?}");
    }

    // The NUL check covers exactly the first 8000 bytes.
    let mut before = vec![b'x'; 8000];
    before.extend_from_slice(b"\0\r\n");
    assert_eq!(encode(&before, "\n"), b"\r\n");
    before[7999] = 0;
    assert_eq!(encode(&before, "\n"), b"\n");
    println!("ok");
}
