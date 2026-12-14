fn main() {
    let mut state = None;
    assert_eq!(sol::run(&mut state), 0);
    assert!(state.is_none());
    state = Some(sol::Row { id: "ready".into(), n: 42 });
    assert_eq!(sol::run(&mut state), 1);
    let row = state.unwrap();
    assert_eq!(row.id, "ready");
    assert_eq!(row.n, 1);
}
