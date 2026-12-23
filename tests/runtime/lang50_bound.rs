fn main() {
    assert_eq!(sol::bound(-1), -1);
    assert_eq!(sol::caller(), 4194304);
    assert_eq!(sol::bound(4194304), 4194304);
    sol::bound(4194305);
}
