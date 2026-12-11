fn main() {
    assert_eq!(sol::build_head(0).ok().unwrap().n, 1);
    assert!(matches!(sol::build_head(1), Err(sol::Refusal::Shape)));
    let t = sol::new_tail("tail", u32::MAX);
    assert_eq!((t.text.as_str(), t.dropped), ("tail", u32::MAX));
    let old = sol::old_tail(&vec![]);
    assert!(old.text.is_empty());
    assert_eq!(old.dropped, 9);
    for s in [None, Some(""), Some("서울")] {
        assert_eq!(sol::text_width(s), s.map_or(-1, |v| v.len() as i64));
    }
    println!("entry conventions ok");
}
