fn main() {
    let a = sol::merge_entry(Vec::new(), "d", &Some("f".to_string()), Some(7));
    let b = sol::merge_entry(a, "d", &None, None);
    println!("{} {} {:?} {:?}", b[0].dir, b[1].dir, b[0].size, b[1].size);
}
