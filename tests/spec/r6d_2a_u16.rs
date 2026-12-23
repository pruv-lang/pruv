fn main() {
    assert_eq!(sol::first(&[0xd800], &[0xdc00]), 0);
    println!("{}", sol::first(&[0xd800], &[0xd800]));
}
