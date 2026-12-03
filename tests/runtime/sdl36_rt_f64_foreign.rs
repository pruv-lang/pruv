fn main() {
    for bits in [0x8000_0000_0000_0000, 0x7ff8_0000_0000_4321] {
        assert_eq!(sol::use_pair(f64::from_bits(bits), &[42]).to_bits(), bits);
        assert_eq!(sol::use_pair(f64::from_bits(bits), &[]), 1.0);
        assert_eq!(sol::encode(f64::from_bits(bits)), bits);
        assert_eq!(sol::restore(bits).to_bits(), bits);
    }
    println!("foreign bits ok");
}
