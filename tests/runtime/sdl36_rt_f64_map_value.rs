fn main() {
    for bits in [0x8000_0000_0000_0000, 0x7ff8_0000_0000_4321] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::record(x, 1).to_bits(), bits);
        assert_eq!(sol::record(x, 2), 7.0);
        assert_eq!(sol::optional(x, true, false).to_bits(), bits);
        assert_eq!(sol::optional(x, false, true), 9.0);
        assert_eq!(sol::optional(x, false, false), 7.0);
    }
    println!("compound map ok");
}
