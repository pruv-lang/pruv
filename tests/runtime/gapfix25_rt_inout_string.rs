fn main() {
    println!("{}", sol::chain(0).as_str());
    println!("{}", sol::chain(2).as_str());
    let big = sol::chain(500);
    let big = big.as_str();
    println!("{} {}", big.len(), &big[big.len() - 8..]);
    println!("{} {}", sol::chain_len(0), sol::chain_len(1000));
    println!("{}", sol::edit().as_str());
    println!("{}", sol::doc().as_str());
}
