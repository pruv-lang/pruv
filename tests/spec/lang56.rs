fn main() {
    let one = sol::Snap { title: "abc".into(), detail: Some("한".into()) };
    let two = sol::Snap { title: "def".into(), detail: None };
    assert_eq!(sol::metered(Some(&one)), 0);
    assert_eq!(sol::metered(None), 0);
    assert!(!sol::stamp_at(""));
    assert!(sol::stamp_at("5."));
    assert!(!sol::stamp_at("한"));
    assert!(sol::changed(None, &one));
    assert!(!sol::changed(Some(&one), &one));
    assert!(sol::changed(Some(&one), &two));
    assert_eq!(sol::detail_len(&one), 3);
    assert_eq!(sol::detail_len(&two), -1);
    // LLVM transfers 12 outer buffers to Rust. The ten names calls reserve
    // n + 1 slots even at n == 0. Only the two space-prefixed pieces calls push.
    for n in [0, 1, 3, 33, 512] {
        let ids: Vec<_> = (0..n).map(|i| match i % 3 {
            0 => String::new(), 1 => "lead".into(), _ => format!("{i}🦀"),
        }).collect();
        for i in 0..=n {
            let got = sol::pick(&ids, i);
            assert_eq!(got, ids.get(i).map(String::as_str));
            if let Some(s) = got.filter(|s| !s.is_empty()) { assert_eq!(s.as_ptr(), ids[i].as_ptr()); }
        }
        for lead in [false, true] {
            let first = String::from("lead");
            let got = sol::names(&first, &ids, lead);
            let want: Vec<_> = lead.then_some(first.as_str()).into_iter()
                .chain(ids.iter().filter(|s| !lead || *s != &first).map(String::as_str)).collect();
            assert_eq!(got, want);
            for (a, b) in got.iter().zip(want) {
                if !b.is_empty() { assert_eq!(a.as_ptr(), b.as_ptr()); }
            }
        }
    }
    assert!(sol::pieces("abc").is_empty());
    let s = " 한";
    assert_eq!(sol::pieces(s)[0].as_ptr(), s[1..].as_ptr());
    assert_eq!(sol::pieces(" "), [""]);
    assert_eq!(sol::probe(s), 4);
    let mut out = String::from("old");
    sol::append(&mut out, s);
    assert_eq!(out, "old 한!");
    assert_eq!(sol::push_parts(s), 4);
    let mut values = vec![9];
    sol::insert_one(&mut values, -7);
    assert_eq!(values, [9, -7]);
    println!("ok");
}
