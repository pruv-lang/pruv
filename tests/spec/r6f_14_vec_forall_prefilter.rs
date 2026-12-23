fn main() {
    println!("{}", sol::total(&vec![1, -1000, 1000, 5], &[3, -2], -5));
    println!("{}", sol::total(&vec![], &[], 0));
    // A bad host element stops the call before the body with the same message as the scalar loop.
    std::panic::set_hook(Box::new(|_| {}));
    let cases: Vec<(Vec<i64>, Vec<i64>, i64)> = vec![
        (vec![1001], vec![], 0),
        (vec![0, 0, 0, -1001], vec![], 0),
        (vec![i64::MIN], vec![], 0),
        (vec![i64::MAX, 0], vec![], 0),
        (vec![1], vec![0, 2000], 0),
        (vec![1], vec![0, -3], -2),
    ];
    for (v, w, lo) in cases {
        let r = std::panic::catch_unwind(|| sol::total(&v, &w, lo));
        match r {
            Ok(x) => println!("accepted {}", x),
            Err(e) => println!("{}", e.downcast_ref::<String>().cloned().unwrap_or_default()),
        }
    }
}
