use sol::R;
fn main() {
    let r = |a: &str, b: &str| R { a: a.to_string(), b: b.to_string() };
    println!("{}", sol::count(&vec![r("k", "k"), r("x", "y"), r("k", "z")], "k"));
}
