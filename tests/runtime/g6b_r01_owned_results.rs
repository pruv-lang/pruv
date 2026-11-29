fn main() {
    // Initialize stdout before measuring allocations from either side of the adapter.
    print!("");
    let before = p12h_count::live();
    println!("{}", sol::text_bytes());
    println!("{}", sol::ext_sum(0));
    println!("{}", sol::ext_sum(3));
    println!("{}", sol::churn(0));
    println!("{}", sol::churn(2));
    println!("{}", sol::churn(5));
    assert_eq!(p12h_count::live(), before);
}
