fn main() {
    sol::run();
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "xyz".to_string()];
    println!("{}", sol::count(&v));
    let e: Vec<String> = Vec::new();
    println!("{}", sol::count(&e));
    let big: Vec<String> = (0..40).map(|i| "q".repeat(i % 3)).collect();
    println!("{}", sol::count(&big));
}
