fn main() {
    let s = sol::mk(vec!["한".into(), "".into()]);
    assert!(sol::maybe(s.clone(), false).is_none());
    let c = s.clone();
    let s = sol::maybe(s, true).unwrap();
    assert!(sol::maybe(sol::mk(vec![]), false).is_none());
    println!("{} {} {} {}", sol::name_len(&s, 0), sol::name_len(&s, 1), sol::name_len(&c, 0), sol::name_len(&c, 1) + 2);
}
