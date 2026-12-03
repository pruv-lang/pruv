fn main() {
    for text in ["1.5", "-0", "inf", "NaN", "1e3", ".5", "5.", "abc", "", "+"] {
        let expected = text.parse::<f64>().map(|v| v.to_string()).unwrap_or_else(|_| "E".into());
        assert!(sol::parsed(text, &expected), "{text:?}");
        println!("{}", expected);
    }

    let values = [0.1, 1e21, 1e-7, -0.0, f64::NAN, f64::NEG_INFINITY,
                  0.1 + 0.2, f64::from_bits(1), f64::MAX];
    let expected = values.iter().map(f64::to_string).collect::<Vec<_>>().join(" ");
    assert!(sol::displays(&expected));
    println!("{}", expected);

    // Same bytes as Rust for 4000 bit patterns (fixed seed): display, and parse of Rust's own output and of `{:e}`.
    let mut seed: u64 = 0x9e3779b97f4a7c15;
    for i in 0..4000u64 {
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
        let bits = if i % 4 == 0 { (seed & 0x000f_ffff_ffff_ffff) | ((1074 + (seed >> 60) as u64 % 8) << 52) } else { seed };
        let x = f64::from_bits(bits);
        let text = x.to_string();
        assert!(sol::shows(bits, &text), "{bits:#x} {text}");
        if x.is_finite() {
            assert!(sol::reads(&text, bits), "{bits:#x} {text}");
            assert!(sol::reads(&format!("{:e}", x), bits), "{bits:#x} {x:e}");
        }
    }
}
