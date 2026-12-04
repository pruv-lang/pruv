fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cd".to_string(), "ab".to_string()];
    let m: Vec<String> = vec!["ab".to_string(), "x".to_string()];
    let key = "ab".to_string();
    println!("{} {}", sol::hits(&key, false, &v, &m), sol::hits(&key, true, &v, &m));
    // a key that borrows bytes of an element (read-only sharing is allowed)
    println!("{}", sol::hits(&v[0], false, &v, &Vec::<String>::new()));
    println!("{}", sol::hits("", false, &v, &v));
}
