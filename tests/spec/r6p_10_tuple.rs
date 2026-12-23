// spec: R-6p-10 accept
fn main() {
    for t in [(i8::MIN, u64::MAX, true), (i8::MAX, 0, false)] {
        assert_eq!(sol::mixed(t), t);
    }
    assert_eq!(sol::swap((7, 42)), (42, 7));
    assert_eq!(sol::sub_pair((7, 42)), -35);
    assert_eq!(sol::record(sol::Rec { p: (-9, true) }).p, (-9, true));
    assert_eq!(sol::nested(((-1234, 255), 42)), ((-1234, 255), 42));
}
