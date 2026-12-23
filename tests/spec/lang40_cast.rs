fn main() {
    for x in [0.0_f64, 0.75, 1.0, 4094.9, 4095.0] {
        assert_eq!(sol::row_index(x), x.floor() as usize);
    }
    for x in 0..=10 { assert_eq!(sol::index_as_float(x), x as f64); }
    for x in [0, 42, 1 << 63, u64::MAX] { assert_eq!(sol::wide_as_float(x), x as f64); }
    for x in [-32768.0, -1.9, 0.0, 32767.9] { assert_eq!(sol::signed(x), x as i16); }
}
