fn main() {
    let a: Option<String> = Some("banana".to_string());
    let b: Option<String> = Some("é-a".to_string());
    let e: Option<String> = Some(String::new());
    println!("{} {} {} {}", sol::tally(&a, ",", &None), sol::tally(&None, "", &None), sol::tally(&b, "--", &a), sol::tally(&e, "x", &e));
}
