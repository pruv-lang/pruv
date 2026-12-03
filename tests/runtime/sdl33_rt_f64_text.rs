fn main() {
    for text in ["1.5", "-0", "inf", "NaN", "1e3", ".5", "5.", "abc", "", "+"] {
        let expected = text.parse::<f64>().map(|v| v.to_string()).unwrap_or_else(|_| "E".into());
        assert!(sol::parsed(text, &expected), "{text:?}");
        println!("{}", expected);
    }

    // Edge parse forms (end audit B, SD-LANG-33): checked against Rust, not printed. The last two are longer than the
    // 256-byte stack copy, so they take the heap path of f64_text.ll.
    let long_one = format!("1{}e-300", "0".repeat(300));
    let long_frac = format!("0.{}1", "0".repeat(400));
    for text in ["infinity", "+InFiNiTy", "-nan", "+nan", "1.e5", "+.5E-3", "1e", "1e+", ".", "e5", "0x10", " 1", "1 ",
                 "-", "--1", "1e400", "-1e-400", "2.2250738585072011e-308", long_one.as_str(), long_frac.as_str()] {
        let expected = text.parse::<f64>().map(|v| v.to_string()).unwrap_or_else(|_| "E".into());
        assert!(sol::parsed(text, &expected), "{text:?}");
        if let Ok(v) = text.parse::<f64>() {
            if !v.is_nan() { assert!(sol::reads(text, v.to_bits()), "{text:?}"); }
        }
    }
    // Display edges: exact binary midpoints near 2^50 and 2^53, exponent fields 1060..=1073, powers of two.
    let mut edge: Vec<u64> = vec![0x3FF0000000000000, 0x43B0000000000000, 0x7FE0000000000000, 0x0010000000000000,
                                  0x0008000000000000, 0x8000000000000001, 0x7FEFFFFFFFFFFFFF];
    for x in [1125899906842624.25f64, 1125899906842624.75, 1125899906842625.5, 9007199254740991.0, 4503599627370495.5] {
        edge.push(x.to_bits());
    }
    for e in 1060u64..=1073 {
        for m in [0u64, 1, 0x8000000000000, 0xFFFFFFFFFFFFF, 0x123456789ABCD] { edge.push((e << 52) | m); }
    }
    for bits in edge {
        let text = f64::from_bits(bits).to_string();
        assert!(sol::shows(bits, &text), "{bits:#x} {text}");
        assert!(sol::reads(&text, bits), "{bits:#x} {text}");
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
