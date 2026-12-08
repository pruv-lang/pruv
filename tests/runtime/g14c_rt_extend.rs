fn main() {
    println!("{:?}", sol::joined(&[1, 2], &[3]));
    println!("{:?}", sol::joined(&[], &[-5, 9223372036854775807, -9223372036854775808, 0, 7]));
    println!("{:?}", sol::joined(&[], &[]));
    println!("{:?}", sol::after_three(&[40, 50]));
    println!("{:?}", sol::flags(&[true, false, true], &[false, true]));
}
