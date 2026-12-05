fn main() {
    let s = sol::mk(sol::pruv_owned::PruvOwned::from_slice(&[0, 2, 3]), &[7, 8, 9]);
    for i in 0..3 { println!("{}", sol::remaining(&s, i)); }
}
