fn main() {
    assert_eq!(sol::probe(true), i64::from(b'o'));
    assert_eq!(sol::probe(false), -1);
    println!("opt vec string ok");
}
