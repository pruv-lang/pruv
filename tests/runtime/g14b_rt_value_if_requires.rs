fn main() {
    println!("{}", sol::pick(&[1, 2, 3], 2, false));
    println!("{}", sol::pick(&[1, 2, 3], 50, true));
    println!("{}", sol::pick(&[1, 2, 3], 50, false));
}
