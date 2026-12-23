use sol::{JNum, JStr, S};
fn main() {
    let a = S { a: JStr::Text("x".to_string()), b: JNum::Num(5) };
    let b = S { a: JStr::Other, b: JNum::Absent };
    println!("{} {}", sol::score(&a), sol::score(&b));
}
