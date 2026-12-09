use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver (element layout); g17_rt_value_child_records.rs is hand Rust. `mk_word` keeps its word ABI.
fn main() {
    let pr = |key: &str, folder: Option<&str>, failures: usize, at: i64| pe::Pr { key: PruvText::from(key), folder: match folder { Some(t) => pe::PruvOption::Some(PruvText::from(t)), None => pe::PruvOption::None }, entry: pe::Entry { failures, at } };
    let a = pr("abc", Some("dir"), 2, 5);
    let b = pr("k", None, 7, 0);
    let (sa, sb) = (sol::score(&a, 10), sol::score(&b, 1));
    let mut v = PruvOwned::with_capacity(2);
    v.push(a);
    v.push(b);
    let o = sol::mk_outer(4);
    let w = sol::mk_word();
    println!("{} {} {}", sa, sb, sol::failures(&v));
    println!("{} {} {} {} {} {}", o.pr.key.as_str(), o.pr.entry.failures, o.pr.entry.at, o.n, w.key, w.tick.at);
}
