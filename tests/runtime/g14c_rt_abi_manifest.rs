fn main() {
    let _ = sol::name(1);
    let n = sol::count(vec!["a".to_string(), "b".to_string()]);
    println!("{} {} {} {:?}", sol::lit(1), sol::head("abc"), n, sol::pick(3));
}
