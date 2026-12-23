fn main() {
    for s in ["", "abc", "한글"] {
        assert_eq!(sol::measured(s), s.len() as i64);
    }
    println!("legacy option ok");
}
