fn main() {
    let mut child = std::process::Command::new(std::env::var("PRUV_PROC_CHILD").unwrap())
        .args(["nap", "5000"]).spawn().unwrap();
    let pid = i64::from(child.id());
    let present = sol::alive(pid);
    let sent = sol::stop(pid);
    if !sent { let _ = child.kill(); }
    child.wait().unwrap();
    assert!(present && sent && !sol::alive(pid));
}
