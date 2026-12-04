fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cde".to_string()];
    println!("{} {}", sol::total(&v), sol::total(&Vec::<String>::new()));
    println!("{}", sol::keep(v));
    // `keep` requires len(words) < 1000: a host call with 1000 words stops before the body.
    std::panic::set_hook(Box::new(|_| {}));
    let big: Vec<String> = vec![String::new(); 1000];
    let r = std::panic::catch_unwind(|| sol::keep(big));
    println!("{}", if r.is_err() { "requires" } else { "accepted" });
}
