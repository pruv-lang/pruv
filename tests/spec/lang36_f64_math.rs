fn main() {
    let cases: [(f64, f64); 9] = [
        (0.04045, 2.4), (0.5, 2.4), (2.0, -3.0), (-2.0, 3.0),
        (-0.0, 3.0), (-0.0, -3.0), (f64::INFINITY, -1.0),
        (-2.0, 0.5), (f64::NAN, 0.0),
    ];
    for (x, exponent) in std::hint::black_box(cases) {
        assert_eq!(sol::power(x, exponent).to_bits(), x.powf(exponent).to_bits());
    }
    for x in std::hint::black_box([4.0_f64, 2.0, -0.0, f64::INFINITY]) {
        assert_eq!(sol::root(x).to_bits(), x.sqrt().to_bits());
    }
    assert!(sol::root(-1.0).is_nan());
}
