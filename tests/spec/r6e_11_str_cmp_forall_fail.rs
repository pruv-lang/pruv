fn main() {
    let words = vec!["a".to_string(), "z".to_string()];
    println!("{}", sol::bounded_count(&words, "m"));
}
