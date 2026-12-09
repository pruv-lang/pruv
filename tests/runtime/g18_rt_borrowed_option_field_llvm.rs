use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g18_rt_borrowed_option_field.rs is hand Rust.
fn main() {
    let a = pe::Att { id: PruvText::from("z"), scene: pe::PruvOption::Some(pe::Scene { clip_id: PruvText::from("abc"), ms: 4 }), tag: pe::PruvOption::None };
    println!("{} {} {} {}", sol::total(5), sol::att_ms(&a), sol::att_ms(&a), sol::copy_len(0));
}
