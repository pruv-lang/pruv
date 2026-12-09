use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g18_rt_option_nested_result.rs is hand Rust.
fn main() {
    let show = |o: Option<pe::Outer>| match o {
        None => String::from("none"),
        Some(p) => format!("{}/{}/{}", &*p.name, &*p.inner.id, p.n),
    };
    let x = pe::PruvRecordOption::Some(pe::Outer { name: PruvText::from("ab"), inner: pe::Inner { id: PruvText::from("c") }, n: 1 });
    println!("{} {} {} {}", show(sol::read(0)), show(sol::read(5)), sol::width(&pe::PruvRecordOption::None), sol::width(&x));
}
