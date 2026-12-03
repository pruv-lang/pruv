fn main() {
    for bits in [0x8000_0000_0000_0000u64, 0x7ff8_0000_0000_4321, 0x3ff0_0000_0000_0001] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::padded(x, 3).to_bits(), bits);
        assert_eq!(sol::padded(x, 4), 7.0);
        assert_eq!(sol::bool_turn(x, true).to_bits(), bits);
        assert_eq!(sol::bool_turn(x, false), 5.0);
        assert_eq!(sol::bool_f64(x, true, true).to_bits(), bits);
        assert_eq!(sol::bool_f64(x, false, true), 4.0);
        assert_eq!(sol::bool_f64(x, false, false), 7.0);
    }
    println!("f64 map cases ok");
}
