fn main() {
    let rows = vec![sol::Row { k: 1, s: String::from("a") }, sol::Row { k: 2, s: String::from("b") }];
    println!("{} {}", sol::run(), sol::by_rows(&rows, 5) + rows[0].k + rows[1].s.len() as i64);
}
