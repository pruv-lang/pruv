fn main() {
    let r = sol::rows_new(vec!["한".into(), "ab".into()], &[true, false], vec!["xyz".into()], &[10]);
    println!("{} {} {}", sol::first_len(&r, 0), sol::first_len(&r, 1), sol::tag_end(&r, 0));
}
