fn main() {
    let words = vec!["a".to_string(), "b".to_string()];
    println!("{}", sol::bounded_count(&words, "m"));
}
