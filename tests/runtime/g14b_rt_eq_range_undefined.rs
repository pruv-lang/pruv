fn main() {
    println!("{}", sol::starts(&[5, 6, 7], &[5, 6]));
    println!("{}", sol::starts(&[5, 6, 7], &[]));
    println!("{}", sol::starts(&[5, 6], &[5, 6, 7]));
}
