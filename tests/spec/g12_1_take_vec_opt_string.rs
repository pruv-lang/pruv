fn main() {
    let a = sol::m(vec!["x".to_string(), "yy".to_string()], &Some("dir".to_string()));
    let b = sol::m(Vec::new(), &None);
    println!("{} {}", a.join(","), b.join(","));
}
