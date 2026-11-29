fn main() {
    for value in [((i64::MIN, true), u8::MAX), ((i64::MAX, false), u8::MIN)] {
        assert_eq!(sol::left(value), value);
    }
    for value in [(u8::MIN, (i16::MAX, (true, u64::MAX))), (u8::MAX, (i16::MIN, (false, u64::MIN)))] {
        assert_eq!(sol::right(value), value);
    }
}
