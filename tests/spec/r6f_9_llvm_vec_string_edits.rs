fn main() {
    let v: Vec<String> = vec!["ab".to_string(), "c".to_string()];
    println!("{} {}", sol::count(&v), sol::count(&Vec::<String>::new()));
    println!("{}", sol::cut(v, 1, 1));
    // `need(k)` fails after the drain / reserve / truncate (three words, drop 1), then on an empty vector's first reserve.
    std::panic::set_hook(Box::new(|_| {}));
    let w: Vec<String> = vec!["xy".to_string(), "z".to_string(), "uvw".to_string()];
    let r = std::panic::catch_unwind(|| sol::cut(w, 1, 5));
    let e = std::panic::catch_unwind(|| sol::cut(Vec::new(), 0, 5));
    println!("{}", if r.is_err() && e.is_err() { "requires" } else { "accepted" });
}
