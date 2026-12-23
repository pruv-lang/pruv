// Hand Rust driver (rs/rust); g17_rt_value_child_records_llvm.rs is the native-layout driver.
fn main() {
    let pr = |key: &str, folder: Option<&str>, failures: usize, at: i64| sol::Pr { key: key.to_string(), folder: folder.map(|s| s.to_string()), entry: sol::Entry { failures, at } };
    let a = pr("abc", Some("dir"), 2, 5);
    let b = pr("k", None, 7, 0);
    let o = sol::mk_outer(4);
    let w = sol::mk_word();
    println!("{} {} {}", sol::score(&a, 10), sol::score(&b, 1), sol::failures(&vec![a, b]));
    println!("{} {} {} {} {} {}", o.pr.key, o.pr.entry.failures, o.pr.entry.at, o.n, w.key, w.tick.at);
}
