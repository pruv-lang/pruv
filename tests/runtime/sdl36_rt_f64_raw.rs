fn main() {
    for bits in [0x8000_0000_0000_0000, 0x7ff8_0000_0000_4321] {
        assert_eq!(unsafe { sol::pruv_raw::pass(f64::from_bits(bits)) }.to_bits(), bits);
    }
    println!("raw bits ok");
}
