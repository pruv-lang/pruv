const WAIT_MS: f64 = 7000.0;
const MARGIN: f64 = WAIT_MS * 0.125;
const DEADLINE: f64 = (WAIT_MS - MARGIN + 0.5) / 2.0;

fn main() {
    assert!(sol::nan_value().is_nan());
    assert_eq!(sol::negated_nan().to_bits(), (-sol::nan_value()).to_bits());
    assert_eq!(sol::deadline().to_bits(), DEADLINE.to_bits());
    assert_eq!(sol::minus_zero().to_bits(), (-0.0_f64).to_bits());
}
