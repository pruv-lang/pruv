// GAPFIX-3B: a host `&[String]` next to a record vec. The record phase once walked each String as an owned
// { ptr, len, cap } descriptor and panicked "invalid representation: N (len of owned buffer)" for non-empty keys.
fn main() {
    let cur = vec![sol::Seen { key: "a".to_string(), at_ms: Some(3) }];
    let keys: Vec<String> = vec!["x".to_string(), "yy".to_string(), "é".to_string()];
    let both = sol::count_both(&cur, &keys);
    assert_eq!(both, 4);
    println!("{both}");
    let none = Vec::new();
    let only = sol::count_both(&none, &keys);
    assert_eq!(only, 3);
    println!("{only}");
}
