fn main() {
    println!("{} {}", sol::mk(0).is_none(), sol::get(sol::mk(7).unwrap()));
    std::panic::set_hook(Box::new(|_| {}));
    let invalid = sol::mk(11).unwrap();
    if std::panic::catch_unwind(|| sol::get(invalid)).is_err() {
        println!("requires");
    }
}
