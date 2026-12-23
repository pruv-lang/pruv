fn main() {
    let a: Option<String> = Some("3".to_string());
    let b: Option<String> = Some("x".to_string());
    let c: Option<String> = Some(String::new());
    println!("{} {} {} {}", sol::budget(&a, &None), sol::budget(&None, &None), sol::budget(&b, &a), sol::budget(&c, &Some("9".to_string())));
}
