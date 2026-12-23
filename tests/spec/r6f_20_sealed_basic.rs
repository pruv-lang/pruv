fn main() {
    let s = sol::mk(vec![0, 2, 3], &[7, 8, 9]);
    for i in 0..3 { println!("{}", sol::remaining(&s, i)); }
}
