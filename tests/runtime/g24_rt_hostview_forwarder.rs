fn main() {
    let p = vec![sol::P { a: "x".into(), s: "abcd".into() }];
    let q = vec![sol::Q { b: "yz".into(), t: "qqqqqqq".into() }];
    println!("{}", sol::mix(&p, &q));
    println!("{}", sol::swap(&q, &p));
}
