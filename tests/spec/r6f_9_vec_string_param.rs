fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cde".to_string()];
    println!("{} {}", sol::total(&v), sol::total(&Vec::new()));
    println!("{}", sol::keep(v));
}
