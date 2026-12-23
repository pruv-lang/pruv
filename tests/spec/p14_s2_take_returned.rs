use sol::E;
fn main() {
    let e = |d: &str| E { dir: d.to_string(), note: "x".to_string(), n: 1 };
    let a = sol::merge(vec![e("a"), e("b")], "b", 5);
    let b = sol::merge(a, "c", 7);
    println!("{} {} {}", b.len(), b[2].dir, b[2].n);
}
