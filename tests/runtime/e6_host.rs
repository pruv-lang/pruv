fn main() {
    let rows = [sol::Row { key: "long".into() }, sol::Row { key: "b".into() }];
    assert!(sol::matches(&rows, &[0, 1]));
    assert!(!sol::matches(&rows, &[0, 2]));
    assert!(sol::every(&rows, &[0, 0], "long"));
    assert!(!sol::every(&rows, &[0, 1], "long"));
    assert!(sol::every(&[], &[], ""));
    assert_eq!(sol::first(&rows, &[2, 0, 1, 1]), 2);
    assert_eq!(sol::first(&[], &[1]), -1);
}
