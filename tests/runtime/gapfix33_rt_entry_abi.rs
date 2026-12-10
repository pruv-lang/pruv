fn main() {
    assert!(sol::entry_plan(0).is_none());
    let p = sol::entry_plan(3).unwrap();
    assert_eq!((p.items.len(), p.more), (3, 6));
    assert!(p.items.iter().all(|i| i.text == "it"));
    drop(p);
    assert!(sol::entry_marks(0).is_none());
    let m = sol::entry_marks(2).unwrap();
    assert_eq!((m.names.len(), m.names[0].as_str(), m.more), (1, "a", 2));
    assert_eq!(m.statuses, vec![sol::Status::Pending, sol::Status::Done]);
    drop(m);
    let toks = vec!["a".to_string(), "bb".to_string()];
    assert_eq!(sol::entry_score(&toks, "abcd"), 4.0);
    assert_eq!(sol::entry_scale(&[1, 2, 3], 0.5), 3.0);
    println!("gapfix33 entry ok");
}
