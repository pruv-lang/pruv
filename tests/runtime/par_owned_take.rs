fn main() {
    let text = || String::from("handed over by the host, long enough to be its own heap block");
    println!("{}", sol::run(text().into(), 9));
    println!("{}", sol::run(text().into(), 0));
}
