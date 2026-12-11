fn main() {
    let rows = [(1i64, true), (2, false)];
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(sol::literal_index(i as i64), row.0);
    }
    println!("ok");
}
