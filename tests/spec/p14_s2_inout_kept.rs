use sol::{G, R};
fn main() {
    let mut g = G { n: 0 };
    let rows = vec![R { s: "abc".to_string(), t: "x".to_string() }, R { s: String::new(), t: String::new() }];
    let back = sol::bump(&mut g, rows);
    println!("{} {}", g.n, back.len());
}
