// Hand Rust driver (rs/rust); g17_rt_usize_payload_enum_llvm.rs is the native-layout driver.
fn main() {
    let a = sol::log_tail("abcd", 9);
    let e = sol::log_tail("", 9);
    let j = sol::job("n");
    let d = match &a { sol::Tail::Log(s, n, m) => format!("{} {} {}", s, n, m), sol::Tail::Empty => "empty".to_string() };
    let mine = sol::Tail::Log("xy".to_string(), 12, 3);
    let jobs = vec![j, sol::Job { name: "m".to_string(), tail: sol::Tail::Log("q".to_string(), 40, 0) }, sol::Job { name: "e".to_string(), tail: sol::Tail::Empty }];
    println!("{} {} {} {}", d, sol::dropped(&a), sol::dropped(&e), sol::dropped(&mine));
    println!("{} {}", jobs[0].name, sol::total(&jobs));
}
