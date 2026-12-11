fn main() {
    let max = (1_i64 << 53) - 1;
    for (size, sent) in [(0, 0), (0, max), (1, 0), (1, max), (3, 1),
                         (max, max - 1), (max, max), (max - 1, max)] {
        for done in [false, true] {
            let expected = if size > 0 {
                1.0_f64.min(sent as f64 / size as f64)
            } else if done { 1.0 } else { 0.0 };
            assert_eq!(sol::upload_ratio(size, sent, done).to_bits(), expected.to_bits());
        }
    }
}
