fn main() {
    let ans = |k: usize, n: &str| sol::Ans { key: k, name: n.to_string() };
    assert_eq!(sol::entry_opt_vec_rec(&None), -1);
    assert_eq!(sol::entry_opt_vec_rec(&Some(vec![])), 0);
    assert_eq!(sol::entry_opt_vec_rec(&Some(vec![ans(3, "ab"), ans(7, "héllo"), ans(900, "x")])), 3 + 2 + 7 + 6);
    assert_eq!(sol::entry_opt_vec_enum(&None), -1);
    assert_eq!(sol::entry_opt_vec_enum(&Some(vec![])), 0);
    assert_eq!(sol::entry_opt_vec_enum(&Some(vec![sol::Eng::Claude, sol::Eng::Codex, sol::Eng::Other(5), sol::Eng::Other(99)])), 16);
    let tx = |s: &str| sol::Tf::Text(s.to_string());
    let th = |a: sol::Tf, b: sol::Tf| sol::Thread { source: a, thread: b };
    assert_eq!(sol::entry_rows(&vec![]), 0);
    let rows = vec![
        sol::Row { row_id: tx("r1"), threads: None },
        sol::Row { row_id: tx("row22"), threads: Some(vec![]) },
        sol::Row { row_id: sol::Tf::Absent, threads: Some(vec![th(tx("src"), tx("thr")), th(sol::Tf::Other, sol::Tf::Other), th(tx("ü"), sol::Tf::Absent)]) },
    ];
    assert_eq!(sol::entry_rows(&rows), (2 + 500) + 5 + (3 + 3 + 7 + 2));
    assert_eq!(sol::entry_src(&sol::Src::Row(tx("abc"), tx("de"))), 3002);
    assert_eq!(sol::entry_src(&sol::Src::Row(tx("abc"), sol::Tf::Other)), -2);
    assert_eq!(sol::entry_src(&sol::Src::Row(sol::Tf::Absent, tx("x"))), -1);
    assert_eq!(sol::entry_src(&sol::Src::Paste(Some(sol::App::Gemini), tx("hello"))), 5000005);
    assert_eq!(sol::entry_src(&sol::Src::Paste(None, tx("hello"))), -4);
    assert_eq!(sol::entry_src(&sol::Src::Other), -7);
    assert_eq!(sol::entry_read_engines(0), None);
    assert_eq!(sol::entry_read_engines(4), Some(vec![sol::Eng::Codex, sol::Eng::Claude, sol::Eng::Other(2), sol::Eng::Codex]));
    assert_eq!(sol::entry_list_engines(0), Err(sol::Fail::Bad));
    assert_eq!(sol::entry_list_engines(60), Err(sol::Fail::Count));
    assert_eq!(sol::entry_list_engines(3), Ok(vec![sol::Eng::Claude, sol::Eng::Other(1), sol::Eng::Claude]));
    assert_eq!(sol::entry_list_engines(1), Ok(vec![sol::Eng::Claude]));
    assert!(sol::entry_read_ans(0).is_none());
    let a = sol::entry_read_ans(2).unwrap();
    assert_eq!(a.len(), 2);
    assert_eq!((a[1].key, a[1].name.as_str()), (1, "ab"));
    assert_eq!(sol::entry_outer(&sol::Outer::Value(sol::E::Text("abcd".to_string()))), 104);
    assert_eq!(sol::entry_outer(&sol::Outer::Value(sol::E::Empty)), 2);
    assert_eq!(sol::entry_outer(&sol::Outer::Empty), 3);
    let hs = vec![sol::Holder { items: Some(vec![sol::Two::A(5), sol::Two::B(37), sol::Two::A(9)]) }, sol::Holder { items: None },
        sol::Holder { items: Some(vec![sol::Two::B(1), sol::Two::A(4)]) }];
    assert_eq!(sol::entry_holders(&hs), 37 + 1000 + 4);
    assert_eq!(sol::entry_pts(&None), -1);
    assert_eq!(sol::entry_pts(&Some(vec![sol::Pt { x: 0.5, k: 3 }, sol::Pt { x: 2.5, k: 42 }])), 42);
    println!("gapfix30 ok");
}
