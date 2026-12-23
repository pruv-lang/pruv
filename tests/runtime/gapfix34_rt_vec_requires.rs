fn main() {
    let xs = vec![sol::Extra { name: "a".to_string(), value: "b".to_string() },
                  sol::Extra { name: "x".repeat(100000), value: String::new() }];
    assert_eq!(sol::name_len_at(&xs, 1), 1);
    assert_eq!(sol::all_short(&xs), 2);
    assert_eq!(sol::all_short(&Vec::new()), 0);
    println!("gapfix34 vec requires ok");
}
