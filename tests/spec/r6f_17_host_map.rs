use std::collections::HashMap;
fn main() {
    let c = sol::counts();
    let mut b: HashMap<String, bool> = HashMap::new();
    b.insert("on".to_string(), true);
    let m = sol::make(3);
    let f = &m["a"];
    println!("{} {} {} {} {} {} {} {} {}", sol::count(&c, "x"), sol::count(&c, "y"), sol::flag(&b, "on"),
        sol::flag(&b, "off"), sol::kind_of(&m, "a"), sol::kind_of(&m, "b"), f.text, f.flag, c.len() * 7);
}
