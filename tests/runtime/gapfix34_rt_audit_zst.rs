fn main() {
    let ones = vec![sol::One::On, sol::One::On, sol::One::On];
    let fs = vec![sol::Flag::On, sol::Flag::Off, sol::Flag::On];
    // a zero-size element type: the Vec data pointer is dangling (address 1), not 8-aligned
    println!("{} {} {}", sol::count_one(&ones), sol::count_on(&fs), sol::count_one(&Vec::new()));
}
