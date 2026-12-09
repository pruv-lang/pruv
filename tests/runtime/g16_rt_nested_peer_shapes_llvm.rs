use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver (element layout); g16_rt_nested_peer_shapes.rs is hand Rust.
fn main() {
    let o = |id: &str, tag: &str, n: i64, note: Option<&str>| pe::Outer { id: PruvText::from(id), mid: pe::Mid { leaf: pe::Leaf { tag: PruvText::from(tag), n }, note: match note { Some(t) => pe::PruvOption::Some(PruvText::from(t)), None => pe::PruvOption::None } } };
    let mut v = PruvOwned::with_capacity(2);
    v.push(o("a", "xy", 3, None));
    v.push(o("b", "\u{e9}", 40, Some("q")));
    println!("{} {}", sol::deep(&v), sol::run());
}
