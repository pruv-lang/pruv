fn main() {
    let m = sol::build("a", "héllo");
    let mut o = std::collections::HashMap::new();
    o.insert(String::from("s"), Some(String::from("ab")));
    o.insert(String::from("n"), None);
    println!("{} {} {} {} {} {} {} {}", sol::run(), m.len(), sol::value_len(&m, "a"), sol::value_len(&m, "gone"),
        sol::opt_len(&o, "s"), sol::opt_len(&o, "n"), sol::opt_len(&o, "z"), m["a"]);
}
