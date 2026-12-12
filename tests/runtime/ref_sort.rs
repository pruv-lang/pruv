fn main() {
    assert!(sol::words());
    assert_eq!(sol::bytes(&[255, 1], &[0]), 1);
    assert!(sol::records());
    assert!(sol::paths("é/dir", "aa"));
    assert_eq!(sol::plain(), 1);
    assert_eq!(sol::deque(), 9);
    println!("true");
}
