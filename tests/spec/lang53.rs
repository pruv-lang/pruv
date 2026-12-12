fn main() {
    if let Some(case) = std::env::args().nth(1) {
        let x = match case.as_str() {
            "nan" => f64::NAN,
            "below" => -1.0,
            "above" => 1000.5,
            "neg" => f64::NEG_INFINITY,
            _ => f64::INFINITY,
        };
        let _ = if case == "one-sided" { sol::lower(x) } else { sol::bounded(x) };
        return;
    }
    for text in ["", "aé東🦀z", "東東", "a\0b", "0123456789abc0123456789abc"] {
        for scalar in ['a', 'é', '東', '🦀', 'z', '\0', '?'] {
            let want = text.char_indices().find(|&(_, c)| c == scalar).map_or(-1, |(i, _)| i as i64);
            assert_eq!(sol::offset(text, scalar as i64), want);
        }
        for pat in ["", "東", "東東", "🦀z", "z", "\0", "23456789abc", "absent"] {
            assert_eq!(sol::search(text, pat), text.find(pat));
        }
    }
    for (s, pat) in [("  é한  ", " 한 "), ("  x  ", " "), (" y ", " z ")] {
        assert_eq!(sol::trimmed_search(s, pat), s.trim_matches(' ').find(pat.trim_matches(' ')));
    }
    for (a, b) in [(i64::MIN, 1), (i64::MAX, -3), (0, 0)] {
        assert_eq!(sol::lesser(a, b), a.min(b));
        assert_eq!(sol::smaller(a as u64, b as u64), (a as u64).min(b as u64));
    }
    for x in std::hint::black_box([0.0_f64, -0.0, 1.0, 2.0, -1.0, f64::NAN, f64::NEG_INFINITY, f64::INFINITY]) {
        let actual = sol::logarithm(x);
        if x.ln().is_nan() { assert!(actual.is_nan()); }
        else { assert_eq!(actual.to_bits(), x.ln().to_bits()); }
    }
    for x in -6..=65 { assert_eq!(sol::classify(x), matches!(x, -5..=-2 | 60..=64)); }
    for x in 0..=255 { assert_eq!(sol::continuation(x), matches!(x, 128..=191)); }
    for x in [0.0_f64, -0.0, 1000.0] { assert_eq!(sol::bounded(x).to_bits(), x.to_bits()); }
    for case in ["nan", "below", "above", "pos", "neg", "one-sided"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap()).arg(case).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        let clause = if case == "above" { "x <= 1000.0" } else { "f64_is_finite(x)" };
        assert!(!output.status.success() && error.contains("requires") && error.contains(clause), "{case}: {output:?}");
    }
}
