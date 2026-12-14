use sol::*;
fn main() {
    let input = vec![Item { id: "same".into() }, Item { id: "same".into() }];
    assert!(empty(&input).is_empty());
    let batches = Source { batches: vec![
        Batch { items: Some(input.clone()) }, Batch { items: None },
        Batch { items: Some(vec![]) }, Batch { items: Some(input.clone()) },
    ] };
    let chosen = nested(&batches);
    assert_eq!(chosen.len(), 2);
    for (item, i) in chosen.iter().zip([0, 3]) {
        assert!(std::ptr::eq(*item, &batches.batches[i].items.as_ref().unwrap()[0]));
    }
    let d = Direct { items: input.clone() };
    assert!(std::ptr::eq(direct(&d)[0], &d.items[1]));
    for extra in [None, Some(vec![]), Some(input.clone())] {
        let m = Mixed { items: input.clone(), extra };
        let chosen = mixed(&m);
        let expected = m.extra.iter().flatten().take(1).chain(&m.items[1..]);
        let expected: Vec<_> = expected.collect();
        assert_eq!(chosen.len(), expected.len());
        for (actual, original) in chosen.into_iter().zip(expected) {
            assert!(std::ptr::eq(actual, original));
        }
    }
    let row = |n| Numbered { id: "same".into(), n };
    let a = vec![row(9)];
    let picked = pick(&a, &Some(vec![row(1), row(2)]));
    assert_eq!(picked.len(), 1);
    assert!(std::ptr::eq(picked[0], &a[0]));
    assert!(pick(&a, &Some(vec![row(2), row(1)])).is_empty());
    assert!(pick(&a, &None).is_empty());
    let b = "saved".to_string();
    let saved = last(&String::from("old"), &b);
    assert_eq!(saved, Some("saved"));
    assert_eq!(replaced(&b), Some("saved"));
    assert_eq!(cleared("old", &b), None);
    let out = selected(&input);
    assert_eq!(out.len(), 2);
    assert!(std::ptr::eq(out[0], &input[1]));
    assert!(std::ptr::eq(out[1], &input[0]));
    assert!(selected(&vec![]).is_empty());
    let mut batch = Batch { items: Some(input) };
    let other = copied(&batch);
    batch.items.as_mut().unwrap()[0].id.clear();
    drop(batch);
    assert_eq!(other.items.unwrap()[0].id, "same");
    assert!(copied(&Batch { items: None }).items.is_none());
    let turn = Turn { approvals: [Some("é"), None, Some(""), Some("é")].into_iter()
        .map(|id| Approval { id: id.map(String::from) }).collect() };
    assert!(remove_once(&turn, "é"));
    assert!(remove_once(&turn, ""));
    assert!(!remove_once(&turn, "no"));
    assert_eq!(turn.approvals[0].id.as_deref(), Some("é"));
    let names: std::collections::HashMap<String, String> =
        [("a", "é"), ("b", "no")].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert!(remove_mapped(&turn, &names, "a"));
    assert!(!remove_mapped(&turn, &names, "b"));
    assert!(!remove_mapped(&turn, &names, "c"));
    assert_eq!(length("", "abc", false, false), -1);
    assert_eq!(length("", "abc", true, false), 0);
    assert_eq!(length("", "abc", true, true), 3);
    let table = Table { rows: vec![Row { cells: vec![Cell::Null, Cell::Num(1.25),
        Cell::Text("é".into()), Cell::Blob(vec![0, 255, 128])] }] };
    assert_eq!(blob_len(&[table]), 3);
    assert_eq!(blob_len(&[]), -1);
    println!("true");
}
