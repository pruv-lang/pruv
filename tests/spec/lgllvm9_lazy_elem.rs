fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cde".to_string()];
    let many: Vec<String> = (0..40).map(|i| "x".repeat(i)).collect();
    println!("{} {} {}", sol::total(&v), sol::total(&Vec::<String>::new()), sol::total(&many));
    println!("{} {}", sol::first_len(&v), sol::first_len(&many));
}
