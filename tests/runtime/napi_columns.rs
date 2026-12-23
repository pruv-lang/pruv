fn main() {
    assert_eq!(sol::probe(true, -0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(sol::probe(true, 1.25), 1.25);
    assert!(sol::probe(true, f64::NAN).is_nan());
    assert_eq!(sol::probe(false, 1.0), -1.0);
}
