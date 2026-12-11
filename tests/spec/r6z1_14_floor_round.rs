fn main() {
    for x in [f64::NEG_INFINITY, -1.9, -0.5, -0.0, 0.0, 0.5, 1.9, f64::MAX, f64::INFINITY] {
        assert_eq!(sol::enclosing(x).to_bits(), x.ceil().to_bits());
    }
    assert!(sol::enclosing(f64::NAN).is_nan());
    println!("{}", sol::run());
}
