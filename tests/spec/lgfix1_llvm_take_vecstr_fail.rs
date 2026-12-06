fn main() {
    let r = sol::rows_new(vec!["한".into(), "ab".into()], &[true], vec!["xyz".into()], &[10]);
    println!("{}", sol::first_len(&r, 0));
}
