fn main() {
    println!("{}", sol::arithmetic(0.1, 0.2));
    println!("{}", sol::arithmetic(4.0, 1.5));
    println!("{}", sol::edges(f64::NAN));
    println!("{}", sol::parts(2.75));
    println!("{}", sol::round_trip(-13));
    println!("{}", sol::bits(0x7ff8000000000001));
}
