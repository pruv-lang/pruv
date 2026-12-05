fn main() {
    let words = vec!["alpha".to_string(), "beta".to_string(), "beta".to_string()];
    let empty = Vec::new();
    println!("{} {} {}", sol::find(&words, "beta"), sol::find(&words, "missing"), sol::find(&empty, ""));
}
