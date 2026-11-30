fn main() {
    println!("{}", sol::era(-5));
    println!("{}", sol::era(146097));
    println!("{}", sol::doe(-5));
    println!("{}", sol::doe(146098));
    println!("{}", sol::both(-7, 2));
    println!("{}", sol::both(-7, -2));
    println!("{}", sol::both(7, -2));
    println!("{}", sol::both(7, 2));
    println!("{}", sol::edge(i64::MIN, i64::MIN));
    println!("{}", sol::edge(-1, i64::MIN));
    println!("{}", sol::edge(i64::MIN, 3));
}
