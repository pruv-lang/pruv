fn main() {
    let result = sol::probe();
    assert_eq!(result, 2);
    println!("{result}");
    let holder = sol::probe_holder();
    assert_eq!(holder, 2);
    println!("{holder}");
}
