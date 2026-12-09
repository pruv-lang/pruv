use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g18_rt_requires_option_record.rs is hand Rust.
fn main() {
    let i = pe::PruvRecordOption::Some(pe::Icons { file: PruvText::from("abc") });
    let n = pe::PruvRecordOption::None;
    println!("{} {} {} {}", sol::f(4, &i), sol::f(5, &n), sol::g(2, &i, Some(sol::D { y: 1 })), sol::g(3, &n, Some(sol::D { y: 0 })));
}
