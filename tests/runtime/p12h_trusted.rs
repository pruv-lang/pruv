fn main() {
    assert_eq!(sol::min_u8(u8::MAX, u8::MIN), u8::MIN);
    assert_eq!(sol::max_u8(u8::MAX, u8::MIN), u8::MAX);
    assert_eq!(sol::min_u16(u16::MAX, u16::MIN), u16::MIN);
    assert_eq!(sol::max_u16(u16::MAX, u16::MIN), u16::MAX);
    assert_eq!(sol::min_u32(u32::MAX, u32::MIN), u32::MIN);
    assert_eq!(sol::max_u32(u32::MAX, u32::MIN), u32::MAX);
    assert_eq!(sol::min_u64(u64::MAX, u64::MIN), u64::MIN);
    assert_eq!(sol::max_u64(u64::MAX, u64::MIN), u64::MAX);
    assert_eq!(sol::min_usize(usize::MAX, usize::MIN), usize::MIN);
    assert_eq!(sol::max_usize(usize::MAX, usize::MIN), usize::MAX);
    assert_eq!(sol::min_i8(i8::MAX, i8::MIN), i8::MIN);
    assert_eq!(sol::max_i8(i8::MAX, i8::MIN), i8::MAX);
    assert_eq!(sol::min_i16(i16::MAX, i16::MIN), i16::MIN);
    assert_eq!(sol::max_i16(i16::MAX, i16::MIN), i16::MAX);
    assert_eq!(sol::min_i32(i32::MAX, i32::MIN), i32::MIN);
    assert_eq!(sol::max_i32(i32::MAX, i32::MIN), i32::MAX);
    assert_eq!(sol::min_isize(isize::MAX, isize::MIN), isize::MIN);
    assert_eq!(sol::max_isize(isize::MAX, isize::MIN), isize::MAX);
    assert_eq!(sol::add_pair(255, 1), (0, true));
    assert_eq!(sol::sub_pair(i32::MIN, 1), (i32::MAX, true));
    assert_eq!(sol::flip_pair(((7, 19), true)), ((19, 7), false));
    assert_eq!(sol::first(&[]), 0);
    assert_eq!(sol::first(&[0xd800]), 0xd800);
    assert_eq!(sol::left_of((3, 9)), 3);
}
