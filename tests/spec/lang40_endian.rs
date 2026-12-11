fn main() {
    for w in [0_i64, -1, 0x89abcdef, i64::MIN, i64::MAX] {
        let mut header = [1_u8, 2, 3, 4, 5, 6];
        header[1..5].copy_from_slice(&(w as u32).to_le_bytes());
        assert_eq!(sol::frame(w), u32::from_le_bytes(header[1..5].try_into().unwrap()));
    }
}
