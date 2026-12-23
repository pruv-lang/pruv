fn main() {
    let s = String::from("abc");
    let v: &str = sol::pruv_proven::clip(sol::PruvStr::new(&s));
    println!("{} {}", v, sol::clip(&s));
}
