fn main() {
    println!("{:?}", sol::joined(&[1, 2], &[3]).as_slice());
    println!("{:?}", sol::joined(&[], &[-5, 9223372036854775807, -9223372036854775808, 0, 7]).as_slice());
    println!("{:?}", sol::joined(&[], &[]).as_slice());
    println!("{:?}", sol::after_three(&[40, 50]).as_slice());
    println!("{:?}", sol::flags(&[true, false, true], &[false, true]).as_slice());
}
