fn main() {
    for (input, want) in [("", ""), ("ASCII\0", "ASCII\0"), ("e\u{301}", "é"),
        ("한", "한"), ("a\u{315}\u{300}", "à\u{315}"), ("\u{344}", "\u{308}\u{301}"),
        ("각", "각"), ("각", "각"), ("가\u{11a7}", "가\u{11a7}"),
        ("a\u{305}\u{301}", "a\u{305}\u{301}"), ("A\u{30a}\u{301}", "Ǻ"),
        ("\u{315}\u{300}b", "\u{300}\u{315}b"), ("\u{9c7}\u{9be}", "\u{9cb}"),
        ("\u{212b}", "Å"), ("\u{1d15e}", "\u{1d157}\u{1d165}"),
        ("\u{1611e}\u{1611e}\u{1611f}", "\u{16126}"),
        ("ﬀ", "ﬀ"), ("é😀", "é😀")] {
        assert_eq!(sol::normalize(input).as_str(), want);
        assert_eq!(sol::normalize_owned(input).as_str(), want);
    }
    assert!(sol::literal());
    assert!(sol::hangul_boundaries());
    assert!(sol::receivers());
    assert_eq!(sol::flags(""), 0);
    for (c, letter, script) in [
        ('한', true, 128), ('힣', true, 128), ('ᄀ', true, 128), ('ㄱ', true, 128),
        ('\u{a960}', true, 128), ('\u{d7b0}', true, 128),
        ('\u{3130}', false, 0), ('\u{d7a4}', false, 0), ('\u{d7ff}', false, 0),
        ('\u{302e}', false, 128), ('\u{302f}', false, 128), ('\u{318f}', false, 0),
        ('\u{321e}', false, 128), ('\u{3260}', false, 128), ('\u{327e}', false, 128),
        ('\u{a97c}', true, 128), ('\u{a97d}', false, 0), ('\u{d7c6}', true, 128),
        ('\u{d7c7}', false, 0), ('\u{d7cb}', true, 128), ('\u{d7fb}', true, 128),
        ('\u{ffbe}', true, 128), ('\u{ffbf}', false, 0), ('\u{ffc2}', true, 128),
        ('\u{ffc8}', false, 0), ('\u{ffd0}', false, 0), ('\u{ffd8}', false, 0),
        ('水', true, 256), ('𠀀', true, 256), ('\u{33479}', true, 256),
        ('\u{3347a}', false, 0), ('々', true, 256), ('〇', false, 256),
        ('あ', true, 512), ('\u{1b001}', true, 512), ('カ', true, 1024),
        ('ｶ', true, 1024), ('\u{1b000}', true, 1024), ('ー', true, 0),
        ('\u{3099}', false, 0), ('A', true, 0), ('é', true, 0), ('İ', true, 0),
        ('Σ', true, 0), ('𐐀', true, 0), ('🦀', false, 0), ('\0', false, 0),
        ('\u{301}', false, 0), ('\u{345}', false, 0), ('\u{2003}', false, 0),
        ('9', false, 0), ('٣', false, 0), ('Ⅳ', false, 0), ('½', false, 0),
    ] {
        let s = c.to_string();
        let expected = [c.is_alphabetic(), c.is_numeric(), c.is_alphanumeric(), c.is_whitespace(),
            c.is_lowercase(), c.is_uppercase(), letter].into_iter().enumerate()
            .fold(script, |mask, (i, set)| mask | ((set as i64) << i));
        assert_eq!(sol::flags(&s), expected, "{c:?}");
        for i in 0..3 {
            assert_eq!(sol::scalar_lower(&s, i), c.to_lowercase().nth(i as usize).map_or(-1, |d| d as i64));
        }
    }
    for s in ["", "한글 가나다 東あカＡ", "İA\0ß", "ΟΣ", "ΟΣΑ", "X\u{301}Σ", "𐐀💡"] {
        assert_eq!(sol::lower(s).as_str(), s.to_lowercase());
        assert_eq!(sol::owned(s).as_str(), s.to_lowercase());
    }
    for s in ["", "한글 abc", "aß\0ﬁ", "ŉǰΐ", "İǅς", "X\u{301}é", "𐐨💡"] {
        assert_eq!(sol::upper(s).as_str(), s.to_uppercase());
        assert_eq!(sol::upper_owned(s).as_str(), s.to_uppercase());
        for c in s.chars() {
            for i in 0..3 {
                let text = c.to_string();
                assert_eq!(sol::scalar_upper(&text, i), c.to_uppercase().nth(i as usize).map_or(-1, |d| d as i64));
            }
        }
    }
    assert_eq!(sol::upper("straße").as_str(), "STRASSE");
}
