use std::collections::HashMap;
fn main() {
    let mut a: HashMap<String, i64> = HashMap::new();
    a.insert("x".to_string(), 5);
    let mut b: HashMap<String, bool> = HashMap::new();
    b.insert("on".to_string(), false);
    let o = sol::one();
    println!("{} {} {} {} {} {} {}", sol::n(&a, "x"), sol::n(&a, "y"), sol::has(&b, "on"), sol::has(&b, "off"),
        sol::tlen(&o, "k"), sol::tlen(&o, "z"), o["k"]);
}
