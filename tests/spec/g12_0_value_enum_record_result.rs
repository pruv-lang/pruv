fn show(r: &sol::R) -> String {
    match r.e { sol::E::A(v) => format!("A({v}) {:?}", r.s), sol::E::B(w) => format!("B({w}) {:?}", r.s) }
}
fn main() {
    println!("{}", show(&sol::make("hi".to_string(), 3)));
    println!("{}", show(&sol::make(String::new(), -2)));
}
