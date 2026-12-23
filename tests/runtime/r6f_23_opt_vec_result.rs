fn main() {
    println!("{:?}", sol::words(-1));
    println!("{:?}", sol::words(0));
    println!("{:?}", sol::words(3));
    println!("{:?}", sol::idx(-1));
    println!("{:?}", sol::idx(1));
    println!("{:?}", sol::wides(0));
    println!("{:?}", sol::wides(1));
    println!("{:?}", sol::halves(0));
    println!("{:?}", sol::halves(1));
    println!("{:?}", sol::nums(0));
    println!("{:?}", sol::nums(5));
    println!("{:?}", sol::signed(0));
    println!("{:?}", sol::signed(1));
    println!("{:?}", sol::flags(-1));
    println!("{:?}", sol::flags(2));
    println!("{} {}", sol::counted(-1), sol::counted(1));
    // drop of an adopted Vec<String> with spare capacity (len < cap) after a push
    let mut w = sol::words(5).unwrap();
    w.push(String::from("host"));
    println!("{} {}", w.len(), w.join(""));
}
