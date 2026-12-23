fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cd".to_string()];
    let p = (sol::pruv_owned::PruvOwned::from_str("xyz"), 7i64);
    println!("{}", sol::n(&v, &p));
}
