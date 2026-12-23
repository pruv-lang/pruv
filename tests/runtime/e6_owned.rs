fn main() {
    let turn = sol::Turn { merged: Some(vec![
        sol::Part { attachment_ids: None },
        sol::Part { attachment_ids: Some(vec![]) },
        sol::Part { attachment_ids: Some(vec!["α".into(), "z".into()]) },
    ]) };
    let mut copy = sol::echo(&turn).merged.unwrap();
    assert!(copy[0].attachment_ids.is_none());
    assert!(copy[1].attachment_ids.as_ref().unwrap().is_empty());
    copy[2].attachment_ids.as_mut().unwrap()[0].push('!');
    assert_eq!(copy[2].attachment_ids.as_ref().unwrap(), &["α!", "z"]);
    assert_eq!(turn.merged.unwrap()[2].attachment_ids.as_ref().unwrap()[0], "α");
    assert!(sol::echo(&sol::Turn { merged: None }).merged.is_none());
    let mut first = None;
    sol::clear(&mut first);
    assert!(first.is_none());
    for _ in 0..3 {
        first = Some(sol::BranchFirst { id: "ready".into(), n: 42 });
        assert_eq!(first.as_ref().unwrap().id, "ready");
        sol::clear(&mut first);
        assert_eq!(first.as_ref().unwrap().id, "");
        assert_eq!(first.as_ref().unwrap().n, 7);
    }
}
