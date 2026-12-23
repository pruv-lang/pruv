fn main() {
    let m = sol::Mode::Plan;
    let v = vec![sol::Opt { mode: m, n: 3 }];
    println!("{} {}", sol::positive(&v), m == sol::Mode::Plan);
}
