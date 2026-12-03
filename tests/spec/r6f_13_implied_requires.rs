fn main() {
    println!("{}", sol::f(&[1, 2], "x", 4, 8));
    // The kept clauses still stop a host caller with bad input before the body.
    std::panic::set_hook(Box::new(|_| {}));
    for (a, n) in [(vec![1i64], 0i64), (vec![], 3), (vec![1], 9)] {
        let r = std::panic::catch_unwind(|| sol::f(&a, "x", 4, n));
        println!("{}", if r.is_err() { "requires" } else { "accepted" });
    }
}
