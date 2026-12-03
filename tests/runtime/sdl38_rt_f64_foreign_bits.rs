fn main() {
    for bits in [0x7ff0_0000_0000_0001u64, 0xfff0_0000_0000_0000, 0x8000_0000_0000_0000, 0x7ff8_0000_0000_4321] {
        let b = bits as i64;
        assert_eq!(sol::opt_bits(b, true).to_bits(), bits);
        assert_eq!(sol::res_val(b).to_bits(), bits);
        assert_eq!(sol::via_map(b, true, 1).to_bits(), bits);
    }
    assert_eq!(sol::opt_bits(0, false), 12.5);
    assert_eq!((sol::via_map(0, false, 1), sol::via_map(0, true, 2)), (3.0, 7.0));
    for c in [i64::MIN, -1, 1, i64::MAX] {
        assert_eq!(sol::res_code(c), c);
    }
    println!("ok");
}
