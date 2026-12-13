fn main() {
    if std::env::args().nth(1).as_deref() == Some("fresh") {
        sol::chat_len(&Some(sol::Chat::Fresh));
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap()).arg("fresh").output().unwrap();
    assert_eq!(out.status.code(), Some(101));
    assert!(String::from_utf8_lossy(&out.stderr).contains("requires violated"));
    println!("{} {} {} {}", sol::chat_len(&None), sol::chat_len(&Some(sol::Chat::Off)), sol::chat_len(&Some(sol::Chat::SameId("abc".to_string()))), sol::chat_len(&Some(sol::Chat::Same)));
}
