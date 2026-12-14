fn main() {
    let pair = [sol::Row { key: "z".into() }, sol::Row { key: "a".into() }];
    assert_eq!(sol::order(&pair), [1, 0]);
    let long: Vec<_> = (0..41).map(|i| sol::Row { key: format!("{}", i % 7) }).collect();
    let mut ids: Vec<_> = (0..long.len()).collect();
    ids.sort_by_key(|&i| &long[i].key);
    assert_eq!(sol::order(&long), ids);
    let inputs: Vec<_> = ["long", "b", "c", ""].iter().map(|key| sol::Input {
        items: if key.is_empty() { vec![] } else { vec![sol::Row { key: (*key).into() }] },
        backup: vec![],
    }).collect();
    assert_eq!(sol::by_width(&inputs), [3, 1, 2, 0]);
    let detail = || sol::Detail { name: "keep".into(), notes: vec!["a".into(), "β".into()] };
    let item = || sol::Item { label: Some("old".into()), info: Some(detail()) };
    let mut s = sol::State { items: Vec::with_capacity(4), backup: vec![item()], extra: Some(detail()),
        revision: 1, title: "original".into(), data: vec![1, 2], tag: Some(5) };
    assert!(!sol::update(&mut s, "empty"));
    s.items.push(item());
    for i in 0..12 {
        let label = format!("turn-{i}");
        assert!(sol::update(&mut s, &label));
        sol::append(&mut s);
        assert_eq!(s.items[0].label.as_ref(), Some(&label));
        assert_eq!(s.items[0].info.as_ref().unwrap().notes[1], "β");
        assert!(s.items.last().unwrap().label.is_none());
        assert_eq!(s.extra.as_ref().unwrap().name, "keep");
        assert_eq!(s.backup[0].label.as_deref(), Some("old"));
    }
    let keys = vec!["selected".to_owned(); 40];
    assert!(!sol::match_label(&mut s, &[], "selected"));
    assert!(sol::match_label(&mut s, &keys[..1], "selected"));
    assert!(sol::update(&mut s, "reset"));
    assert!(sol::match_label(&mut s, &keys, "selected"));
    assert_eq!(s.items[0].label.as_deref(), Some("selected"));
    let rows = |n| (0..n).map(|i| sol::Row { key: i.to_string() }).collect();
    let input = Some(sol::Input { items: rows(s.items.len()), backup: rows(s.backup.len()) });
    let direct = input.as_ref().unwrap();
    assert_eq!(sol::count(direct), 13);
    assert_eq!(sol::through_helper(direct), 1);
    assert_eq!(sol::only_contract(direct), 13);
    assert_eq!(s.revision, 1);
    assert_eq!(s.title, "original");
    assert_eq!(s.data, [1, 2]);
    assert_eq!(s.tag, Some(5));
    sol::clear_extra(&mut s);
    assert!(s.extra.is_none() && s.tag.is_none() && s.backup.is_empty());
    sol::restore(&mut s);
    assert_eq!(s.extra.as_ref().unwrap().name, "again");
    assert_eq!(s.tag, Some(9));
    assert_eq!(s.revision, 2);
    assert_eq!(s.title, "updated");
    assert_eq!(s.data, [42, 2]);
    assert!(s.backup.is_empty());
    assert_eq!(s.items[0].label.as_deref(), Some("selected"));
    println!("{} {} {} {}", sol::selected(&None), sol::selected(&input),
        sol::read_backup(&input, true), sol::read_backup(&input, false));
}
