fn main() {
    let c = sol::counts(20);
    let f = sol::flags();
    let t = sol::texts("zz");
    let e = sol::counts(0);
    let mut keys: Vec<_> = t.iter().map(|(k, v)| format!("{k}={v}")).collect();
    keys.sort();
    println!("{} {} {} {} {}", c.len(), c["kkkkk"], f["t"], f["f"], keys.join(","));
    println!("{} {} {} {} {}", sol::count(&c, "kkk"), sol::count(&c, "q"), sol::flag(&f, "t"), sol::flag(&f, "f"), sol::flag(&e.iter().map(|(k, v)| (k.clone(), *v != 0)).collect(), "t"));
    println!("{} {} {} {}", sol::text_len(&t, "a"), sol::text_len(&t, "b"), sol::text_len(&t, "c"), sol::both(&c, &t, "a"));
    println!("{} {}", e.len(), sol::count(&e, "k"));
}
