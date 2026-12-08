use sol::R;
fn main() {
    let r = |s: &str| R { s: s.to_string(), t: "t".to_string(), k: false };
    println!("{}", sol::read(&vec![r("x")]));
}
