fn main() {
    let s = "a/é";
    let mut out = vec!["old"];
    out.clear();
    out.push(&s[..1]);
    out.push(&s[2..]);
    out.push("!");
    assert_eq!(out, ["a", "é", "!"]);
    assert_eq!(sol::checksum(), out[0].as_bytes()[0] as i64);
    println!("{}", sol::checksum());
}
