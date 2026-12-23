fn main() {
    assert_eq!(sol::probe(0.5, 2.25), 2.25 + 9.0);
    assert_eq!(sol::probe(-1.5, 0.125), 0.125 + 9.0);
    for b in [0x8000_0000_0000_0000u64, 0x7ff8_0000_0000_0001, 0x0000_0000_0000_0001, 0x3ff0_0000_0000_0000] {
        assert_eq!(sol::bits(f64::from_bits(b)), b, "{b:x}");
    }
    println!("f64 map ok");
}
