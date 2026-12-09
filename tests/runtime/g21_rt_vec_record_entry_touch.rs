fn item(key: &str, ap: Option<(&str, bool, Option<&str>)>, kids: &[&str]) -> sol::Item {
    sol::Item {
        key: key.to_string(),
        note: Some(format!("note-{key}")),
        ap: ap.map(|(id, a, why)| sol::Ap { id: id.to_string(), kind: if a { sol::K::A } else { sol::K::B }, why: why.map(|w| w.to_string()) }),
        kids: kids.iter().enumerate().map(|(i, n)| sol::Kid { name: n.to_string(), n: i as i64 }).collect(),
        rank: key.len() as i64,
    }
}
fn main() {
    let mut xs = vec![
        item("one", None, &["k1", "kid2"]),
        item("two", Some(("ap-2", false, Some("because"))), &[]),
        item("three", Some(("a3", false, None)), &["x"]),
    ];
    println!("{} {} {} {} {}", sol::any_a(&xs), sol::count_ap(&xs), sol::score_at(&xs, 1), sol::score_at(&xs, 2), sol::score_at(&xs, 0));
    println!("{} {} {} {} {}", sol::id_len_at(&xs, 1), sol::id_len_at(&xs, 0), sol::kid_sum(&xs), sol::find_key(&xs, "three"), sol::find_key(&xs, "none"));
    // the host changes the vector between calls: every call sees the current elements
    xs[0].ap = Some(sol::Ap { id: "fresh-id".to_string(), kind: sol::K::A, why: Some("w".to_string()) });
    xs.push(item("four", None, &["abcdef"]));
    println!("{} {} {} {} {}", sol::any_a(&xs), sol::count_ap(&xs), sol::score_at(&xs, 0), sol::id_len_at(&xs, 0), sol::kid_sum(&xs));
    let mut c = sol::Count { hits: 1, name: "c".to_string() };
    sol::tally(&mut c, &xs);
    xs[0].ap = None;
    sol::tally(&mut c, &xs);
    println!("{} {} {}", c.hits, c.name, sol::any_a(&vec![]));
    println!("{} {}", xs[1].note.as_deref().unwrap_or(""), xs[2].rank);
    let rows = vec![sol::Row { name: "r".to_string(), fl: sol::Fl { mark: Some(7) }, tags: vec!["t1".to_string(), "t2".to_string()] }];
    println!("{} {} {}", sol::first_flag(&vec![sol::Fl { mark: Some(7) }]), sol::row_flag(&rows), sol::row_tags(&rows));
}
