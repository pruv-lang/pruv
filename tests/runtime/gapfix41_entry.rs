fn main() {
    let invalid = [
        -f64::from_bits(1),
        f64::from_bits(1000.0_f64.to_bits() + 1),
        f64::NAN,
        f64::NEG_INFINITY,
        f64::INFINITY,
    ];
    let split = [
        (11.0, f64::NAN, 0.0, "f64_is_finite"),
        (0.0, 0.0, f64::INFINITY, "f64_is_finite"),
        (11.0, 20.0, 0.0, "x <="),
        (10.0, 20.0, 0.0, "y >"),
    ];
    if let Some(arg) = std::env::args().nth(1) {
        let i = arg.parse::<usize>().unwrap();
        if i > invalid.len() {
            let (x, y, z, _) = split[i - invalid.len() - 1];
            sol::split(x, y, z);
        } else if i == invalid.len() {
            sol::lower(f64::INFINITY);
        } else {
            sol::bounded(invalid[i]);
        }
        return;
    }
    for i in 0..=invalid.len() + split.len() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .arg(i.to_string()).output().unwrap();
        let msg = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(101), "{i}: {msg}");
        if i > invalid.len() {
            assert!(msg.contains("requires violated: crate::split:") && msg.contains(split[i - invalid.len() - 1].3), "{msg}");
            continue;
        }
        let name = if i == invalid.len() { "lower" } else { "bounded" };
        assert!(msg.contains(&format!("requires violated: crate::{name}:")) && msg.contains("f64_is_finite"), "{i}: {msg}");
    }
    for x in [-0.0_f64, 0.0, f64::from_bits(1), 1000.0] {
        assert_eq!(sol::bounded(x).to_bits(), x.to_bits());
    }
    assert_eq!(sol::split(-10.0, 19.0, f64::MAX), -10.0);
    assert_eq!(sol::lower(f64::MAX), f64::MAX);
    let values = [f64::NAN, f64::from_bits(0x7ff0_0000_0000_0001),
                  f64::NEG_INFINITY, -3.0, -0.0, 0.0, 7.0, f64::INFINITY];
    for x in values {
        for y in values {
            for (got, want) in [(sol::minimum(x, y), x.min(y)), (sol::maximum(x, y), x.max(y))] {
                if x.is_nan() && y.is_nan() {
                    assert!(got.is_nan());
                } else if x == 0.0 && y == 0.0 && x.to_bits() != y.to_bits() {
                    assert_eq!(got, 0.0); // SPEC allows either sign on a tie.
                } else {
                    assert_eq!(got.to_bits(), want.to_bits(), "{x}, {y}");
                }
            }
        }
    }
    for (a, b) in [(0, 255), (255, 0), (128, 127), (255, 255)] {
        assert_eq!(sol::diff(&[a], &[b]), i32::from(a) - i32::from(b));
    }
    for x in [0, 255, 256, 32768, 65535] {
        assert_eq!(sol::unit(&[x]), x);
    }
}
