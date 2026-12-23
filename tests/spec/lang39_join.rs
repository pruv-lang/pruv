fn main() {
    for (a, b, sep) in [("", "", ""), ("", "", "🦀"), ("a", "b", ""), ("東", "🦀", "\0é")] {
        let hand = [a, b].join(sep);
        assert_eq!(sol::join_owned(a, b, sep).as_str(), hand);
        assert_eq!(sol::join_views(a, b, sep).as_str(), hand);
        assert_eq!(sol::join_empty(sep).as_str(), Vec::<String>::new().join(sep));
    }
    println!("ok");
}
