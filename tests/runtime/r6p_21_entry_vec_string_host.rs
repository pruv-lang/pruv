use sol::pruv_elements as pe;
use sol::pruv_owned::PruvOwned;

fn owned(s: &str) -> PruvOwned<u8> {
    PruvOwned::from_slice(s.as_bytes())
}

// GAPFIX-3B: a host `&[String]` next to a record vec. The record phase once walked each String as an owned
// { ptr, len, cap } descriptor and panicked "invalid representation: N (len of owned buffer)" for non-empty keys.
fn main() {
    let mut cur = PruvOwned::with_capacity(1);
    cur.push(pe::Seen { key: owned("a"), at_ms: pe::PruvOption::Some(3) });
    let keys: Vec<String> = vec!["x".to_string(), "yy".to_string(), "é".to_string()];
    let both = sol::count_both(&cur, &keys);
    assert_eq!(both, 4);
    println!("{both}");
    let none: PruvOwned<pe::Seen> = PruvOwned::with_capacity(0);
    let only = sol::count_both(&none, &keys);
    assert_eq!(only, 3);
    println!("{only}");
}
