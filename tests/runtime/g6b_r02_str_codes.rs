fn main() {
    // Initialize stdout before measuring allocations from either side of the adapter.
    print!("");
    let before = p12h_count::live();
    println!("{}", sol::code_sum(""));
    println!("{}", sol::code_sum("ab"));
    println!("{}", sol::code_sum("한"));
    assert_eq!(p12h_count::live(), before);
}
