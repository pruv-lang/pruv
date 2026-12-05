fn main() {
    let a: Vec<String> = vec!["ab".to_string(), String::new(), "cde".to_string()];
    let b: Vec<String> = vec!["x".repeat(16), "y".to_string(), String::new()];
    println!("{} {}", sol::pair_len(&a, &b), sol::pair_len(&Vec::<String>::new(), &Vec::<String>::new()));
}
