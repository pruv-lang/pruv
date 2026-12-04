fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cd".to_string()];
    let p = (sol::pruv_owned::PruvOwned::<u8>::from_slice(b"xyz"), 7i64);
    println!("{}", sol::n(&v, &p));
}
