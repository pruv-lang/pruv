fn main() {
    let v: Vec<String> = vec!["ab".to_string(), String::new(), "cde".to_string()];
    println!("{} {}", sol::total(&v), sol::total(&Vec::<String>::new()));
    println!("{}", sol::keep(v));
    // The LLVM runtime stops the process on a failed `requires` (no unwind): the 1000-word call is the last line.
    let big: Vec<String> = vec![String::new(); 1000];
    println!("{}", sol::keep(big));
}
