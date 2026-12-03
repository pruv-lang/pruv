fn main() {
    println!("{}", sol::probe(0));
    println!("{}", sol::probe(1u64 << 63));
    println!("{}", sol::probe(u64::MAX));
    println!("{}", sol::kinds(0));
    println!("{}", sol::kinds(u64::MAX));
    println!("{}", sol::top());
    println!("{}", sol::same(u64::MAX));
    println!("{}", sol::same(1u64 << 63));
    println!("{}", sol::same(0));
    println!("{}", sol::guarded());
}
