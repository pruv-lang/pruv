fn main() {
    let s = sol::mk(vec!["한".into(), "".into()]);
    println!("{} {}", sol::name_len(&s, 0), sol::name_len(&s, 1));
}
