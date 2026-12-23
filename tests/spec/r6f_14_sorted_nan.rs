fn main() {
    println!("{}", sol::f(&[1.0, 2.0, 2.0]));
    std::panic::set_hook(Box::new(|_| {}));
    for a in [vec![f64::NAN], vec![1.0, f64::NAN], vec![2.0, 1.0]] {
        let r = std::panic::catch_unwind(|| sol::f(&a));
        match r {
            Ok(x) => println!("accepted {}", x),
            Err(e) => println!("{}", e.downcast_ref::<String>().cloned().unwrap_or_default()),
        }
    }
}
