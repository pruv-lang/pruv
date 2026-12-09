use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver (element layout); g17_rt_usize_payload_enum.rs is hand Rust.
fn main() {
    let a = sol::log_tail("abcd", 9);
    let e = sol::log_tail("", 9);
    let j = sol::job("n");
    let d = match &a { pe::Tail::Log(s, n, m) => format!("{} {} {}", s.as_str(), n, m), pe::Tail::Empty => "empty".to_string() };
    let mine = pe::Tail::Log(PruvText::from("xy"), 12, 3);
    println!("{} {} {} {}", d, sol::dropped(&a), sol::dropped(&e), sol::dropped(&mine));
    let mut jobs = PruvOwned::with_capacity(3);
    let first = j.name.as_str().to_string();
    jobs.push(j);
    jobs.push(pe::Job { name: PruvText::from("m"), tail: pe::Tail::Log(PruvText::from("q"), 40, 0) });
    jobs.push(pe::Job { name: PruvText::from("e"), tail: pe::Tail::Empty });
    println!("{} {}", first, sol::total(&jobs));
}
