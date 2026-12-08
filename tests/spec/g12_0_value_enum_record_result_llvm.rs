fn show(r: &sol::R) -> String {
    match r.e { sol::E::A(v) => format!("A({v}) {:?}", r.s), sol::E::B(w) => format!("B({w}) {:?}", r.s) }
}
fn main() {
    println!("{}", show(&sol::make(sol::pruv_owned::PruvOwned::from_str("hi"), 3)));
    println!("{}", show(&sol::make(sol::pruv_owned::PruvOwned::from_str(""), -2)));
}
