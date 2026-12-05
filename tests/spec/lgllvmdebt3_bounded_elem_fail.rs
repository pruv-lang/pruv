fn main() {
    let a: Vec<String> = vec!["ab".to_string()];
    let b: Vec<String> = vec!["z".repeat(17)];
    println!("{}", sol::pair_len(&a, &b));
}
