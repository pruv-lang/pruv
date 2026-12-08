use sol::pruv_elements::{JNum, JStr, S};
use sol::pruv_owned::PruvOwned;

fn main() {
    let a = S { a: JStr::Text(PruvOwned::from_str("x")), b: JNum::Num(5) };
    let b = S { a: JStr::Other, b: JNum::Absent };
    println!("{} {}", sol::score(&a), sol::score(&b));
}
