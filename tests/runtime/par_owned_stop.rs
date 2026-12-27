fn main() {
    let s = String::from("handed over by the host, long enough to be its own heap block");
    println!("{}", sol::run(s.into(), 5));
}
