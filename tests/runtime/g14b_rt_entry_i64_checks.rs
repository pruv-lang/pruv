fn main() {
    println!("{}", sol::plan(-1, 0, &None));
    println!("{}", sol::plan(4194304, 63, &Some("abc".to_string())));
    let t = Some("ab".to_string());
    println!("{}", sol::plan(7, 1, &t));
    println!("{}", t.unwrap());
    println!("{}", sol::plan(1, 1, &Some("abcd".to_string())));
}
