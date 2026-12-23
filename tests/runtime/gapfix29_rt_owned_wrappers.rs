fn main() {
    assert_eq!(sol::probe_opt_vec_enum(0), -1);
    assert_eq!(sol::probe_opt_vec_enum(3), 7);
    assert_eq!(sol::probe_opt_vec_field(0), 0);
    assert_eq!(sol::probe_opt_vec_field(5), 5);
    assert_eq!(sol::probe_vec_rec_str_enum(1), 3);
    assert_eq!(sol::probe_opt_vec_rec(3), 1);
    assert_eq!(sol::probe_opt_vec_rec(9), 0);
    assert_eq!(sol::probe_opt_rec_vec(0), -1);
    assert_eq!(sol::probe_opt_rec_vec(3), 5);
    assert_eq!(sol::probe_opt_rec_str_enum(-1), -1);
    assert_eq!(sol::probe_opt_rec_str_enum(0), 0);
    assert_eq!(sol::probe_opt_rec_str_enum(4), 3);
    assert_eq!(sol::probe_enum_payload_vec(0), -1);
    assert_eq!(sol::probe_enum_payload_vec(2), 3);
    assert_eq!(sol::probe_result_vec(0), -1);
    assert_eq!(sol::probe_result_vec(60), -2);
    assert_eq!(sol::probe_result_vec(4), 4);
    let servers = vec![
        sol::Mcp { on: true, flags: sol::Flags { a: true, b: false }, scope: sol::Scope::All },
        sol::Mcp { on: true, flags: sol::Flags { a: true, b: true }, scope: sol::Scope::Project("p1".to_string()) },
        sol::Mcp { on: true, flags: sol::Flags { a: true, b: true }, scope: sol::Scope::Project("p2".to_string()) },
        sol::Mcp { on: false, flags: sol::Flags { a: true, b: true }, scope: sol::Scope::All },
    ];
    assert_eq!(sol::entry_usable(&servers, "p1"), 2);
    assert_eq!(sol::entry_ex(&None), -1);
    assert_eq!(sol::entry_ex(&Some(sol::Ex { count: 1, paths: vec!["abcd".to_string()] })), 4);
    assert_eq!(sol::entry_tg(&None), -1);
    assert_eq!(sol::entry_tg(&Some(sol::Tg { on: true, model: sol::Tf::Text("hello".to_string()) })), 5);
    assert_eq!(sol::entry_tg(&Some(sol::Tg { on: true, model: sol::Tf::Absent })), 0);
    assert_eq!(sol::probe_result_vec_rec(0), -1);
    assert_eq!(sol::probe_result_vec_rec(3), 3);
    println!("gapfix29 ok");
}
