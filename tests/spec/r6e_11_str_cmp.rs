fn main() {
    let ordered = sol::ordered("ab", "abc");
    println!("{}", i64::from(ordered) * sol::run());
}
