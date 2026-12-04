fn main() {
    let v: Vec<String> = vec!["ab".to_string(), "c".to_string()];
    println!("{} {}", sol::count(&v), sol::count(&Vec::<String>::new()));
    println!("{}", sol::cut(v, 1, 1));
    // The LLVM runtime stops the process on the failing inner `requires` (no unwind), so one failing call: an empty
    // vector whose first reserve allocates (the take handoff must free that buffer).
    println!("{}", sol::cut(Vec::new(), 0, 5));
}
