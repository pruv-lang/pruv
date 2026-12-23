fn main() {
    for o in [None, Some(0), Some(100)] {
        assert_eq!(sol::read(o), o.unwrap_or(0));
        assert_eq!(sol::present(o), o.is_some());
    }
    assert!(sol::route("").is_none());
    assert!(matches!(sol::route("0123456789"), Some(sol::Route::X)));
    sol::read(Some(101));
}
