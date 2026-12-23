fn main() {
    for n in [0usize, 4, usize::MAX, 1usize << 63] {
        let d = sol::pick(n);
        println!("{}", sol::back(d));
    }
    println!("{}", sol::back(sol::DRef::Source(usize::MAX)));
    println!("{}", sol::total(sol::counts(1, u64::MAX)));
    println!("{}", sol::total(sol::counts(1, 0)));
    match sol::counts(u64::MAX, 1 << 63) { sol::Counts::Progress(d, t) => println!("{} {}", d, t), sol::Counts::Idle => println!("idle") }
}
