// Linux gives connect() the even ephemeral ports in turn, so a few thousand tries on one closed even port meet a
// self-connect there. Elsewhere the port is not an ephemeral one (and Windows takes seconds to refuse), so a few
// tries only check the refusal. A listening port still connects.
fn closed_port() -> i64 {
    (45000..46000)
        .step_by(2)
        .find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .unwrap() as i64
}

fn main() {
    let port = closed_port();
    let stop = std::sync::Arc::new(pruv_fs::new_cancel(-1));
    let tries = if cfg!(target_os = "linux") { 40_000 } else { 3 };
    for i in 0..tries {
        let e = sol::plain(port);
        assert!(e == 2, "plain connect {i}: {e}");
        let e = sol::bounded(&stop, port);
        assert!(e == 2, "bounded connect {i}: {e}");
    }
    let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listening = open.local_addr().unwrap().port() as i64;
    assert_eq!(sol::plain(listening), 0);
    assert_eq!(sol::bounded(&stop, listening), 0);
    println!("refused");
}
