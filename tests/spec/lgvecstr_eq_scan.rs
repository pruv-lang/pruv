fn main() {
    let words = vec!["alpha".to_string(), "beta".to_string(), "beta".to_string()];
    let empty = Vec::new();
    println!("{} {} {}", sol::find(&words, "beta"), sol::find(&words, "missing"), sol::find(&empty, ""));
    println!("{} {} {}", sol::find_let(&words, "beta"), sol::find_let(&words, "missing"), sol::find_let(&empty, ""));
    println!("{} {}", sol::first_len(&words), sol::first_len(&empty));
}
