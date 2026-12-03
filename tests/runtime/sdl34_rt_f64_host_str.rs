fn main() {
    assert!(sol::shows(0.5, "ab"));
    assert!(!sol::shows(0.5, ""));
    assert!(!sol::shows(-0.0, "x"));
    assert!(!sol::shows(f64::NAN, "x"));
    assert_eq!(sol::pick("abc", 2.5, "é"), 2.5);
    assert_eq!(sol::pick("a", 2.5, "é"), -1.0);
    println!("f64 str host ok");
}
