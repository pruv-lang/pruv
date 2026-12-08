fn main() {
    let a = sol::ahead_behind(0).unwrap();
    println!("{} {} {}", a.ahead, a.behind, sol::ahead_behind(1).is_none());
}
