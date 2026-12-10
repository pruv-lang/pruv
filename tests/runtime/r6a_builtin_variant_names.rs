fn main() {
    let a = sol::run(0);
    let b = sol::run(1);
    let c = sol::run(5);
    let d = sol::run(42);
    println!("{} {} {} {}", sol::score(a), sol::score(b), sol::score(c), sol::score(d));
    println!("{}", sol::total(7));
    println!("{}", sol::score(sol::bump(sol::RunResult::Some(4))));
    println!("{}", sol::score(sol::bump(sol::RunResult::Ok)));
}
