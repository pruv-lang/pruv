fn main() {
    let v = vec![sol::E::Text("still borrowed".into()), sol::E::Empty];
    assert_eq!(sol::f(&v), 0);
    assert!(matches!(&v[0], sol::E::Text(s) if s == "still borrowed"));
}
