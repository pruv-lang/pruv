use sol::pruv_elements::{K, PruvOption};
use sol::pruv_owned::PruvOwned;
fn opt<T: std::fmt::Debug + Copy>(o: &PruvOption<T>) -> String { match o { PruvOption::Some(v) => format!("Some({:?})", v), PruvOption::None => "None".to_string() } }
fn main() {
    let mut rows = PruvOwned::<K>::with_capacity(4);
    rows.push(K { id: 1, last_ms: PruvOption::Some(5), seen: PruvOption::Some(false) });
    rows.push(K { id: 2, last_ms: PruvOption::None, seen: PruvOption::Some(true) });
    rows.push(K { id: 3, last_ms: PruvOption::Some(-9), seen: PruvOption::None });
    rows.push(K { id: 4, last_ms: PruvOption::Some(i64::MAX), seen: PruvOption::Some(true) });
    let empty = PruvOwned::<K>::with_capacity(0);
    let made = sol::make(7);
    let shown: Vec<String> = made.as_slice().iter().map(|k| format!("{}:{}:{}", k.id, opt(&k.last_ms), opt(&k.seen))).collect();
    println!("{} {} {} {}", sol::newest(&rows), sol::seen_count(&rows), sol::newest(&empty), shown.join(","));
}
