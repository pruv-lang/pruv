use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g18_rt_enum_payload_enum_field.rs is hand Rust.
fn main() {
    let ap = |b: pe::By| pe::WOutcome::Applied(PruvText::from("t"), PruvText::from("a"), PruvText::from("op"), b);
    let w1 = pe::Write { n: 1, outcome: ap(pe::By::User) };
    let w2 = pe::Write { n: 2, outcome: pe::WOutcome::Discarded(PruvText::from("xyz")) };
    let l1 = pe::Log { n: 3, outcome: pe::PruvOption::Some(ap(pe::By::Bot)) };
    let l2 = pe::Log { n: 4, outcome: pe::PruvOption::None };
    println!("{} {} {} {}", sol::write_code(&w1), sol::write_code(&w2), sol::log_code(&l1), sol::log_code(&l2));
    let m: Vec<i64> = (0..4).map(|k| sol::write_code(&sol::make(k))).collect();
    println!("{:?}", m);
    let mw = pe::MWrite { n: 1, outcome: pe::PruvOption::Some(pe::MOutcome::Applied(PruvText::from("x"), pe::PruvOption::Some(pe::By::Main))) };
    let mn = pe::MWrite { n: 2, outcome: pe::PruvOption::Some(pe::MOutcome::Applied(PruvText::from("x"), pe::PruvOption::None)) };
    let k = match sol::mmake(2) { pe::MOutcome::Applied(_, pe::PruvOption::Some(pe::By::Bot)) => 1, _ => 0 };
    println!("{} {} {} {} {} {}", sol::mwrite_code(&mw), sol::mwrite_code(&mn), sol::mround(0), sol::mround(1), sol::mround(2), k);
}
