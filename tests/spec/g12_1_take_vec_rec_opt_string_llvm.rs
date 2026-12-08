use sol::pruv_elements::{Entry, PruvOption};
use sol::pruv_owned::{PruvOwned, PruvText};
fn text(s: &PruvText) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
fn size(s: &PruvOption<u64>) -> String { match s { PruvOption::Some(n) => format!("Some({n})"), PruvOption::None => "None".to_string() } }
fn main() {
    let a = sol::merge_entry(PruvOwned::<Entry>::with_capacity(0), "d", &Some("f".to_string()), &PruvOption::Some(7));
    let b = sol::merge_entry(a, "d", &None, &PruvOption::None);
    let e = b.as_slice();
    println!("{} {} {} {}", text(&e[0].dir), text(&e[1].dir), size(&e[0].size), size(&e[1].size));
}
