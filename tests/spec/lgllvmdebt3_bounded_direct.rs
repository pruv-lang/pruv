fn main() {
    let a: Vec<String> = vec!["abc".to_string(), "x".repeat(16)];
    println!("{} {} {}", sol::all_len(&a), sol::head_len(&a), sol::head_len(&Vec::<String>::new()));
}
