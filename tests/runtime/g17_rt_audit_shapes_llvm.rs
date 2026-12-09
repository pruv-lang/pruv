use sol::pruv_elements as pe;
use sol::pruv_owned::PruvText;

// LLVM host driver (element layout); g17_rt_audit_shapes.rs is hand Rust.
fn main() {
    let e = pe::PruvRecordOption::Some(pe::E::V(pe::C { x: true }, PruvText::from("abc")));
    let f = pe::PruvRecordOption::Some(pe::E::V(pe::C { x: false }, PruvText::from("ab")));
    println!("{} {} {} {}", sol::opt_e(&pe::PruvRecordOption::None), sol::opt_e(&pe::PruvRecordOption::Some(pe::E::N)), sol::opt_e(&e), sol::opt_e(&f));
    println!("{} {} {} {}", sol::opt_g(&pe::PruvRecordOption::None), sol::opt_g(&pe::PruvRecordOption::Some(pe::G::N)), sol::opt_g(&pe::PruvRecordOption::Some(pe::G::W(pe::PruvOption::None))), sol::opt_g(&pe::PruvRecordOption::Some(pe::G::W(pe::PruvOption::Some(77)))));
    println!("{} {}", sol::req(&e, 5), sol::req(&pe::PruvRecordOption::None, 6));
    let r = sol::rf_make(1.25);
    let rv = sol::rv_make(4);
    let rw = sol::rv_make(0);
    let v = |x: &pe::Vv| match x { pe::Vv::On(n) => *n, pe::Vv::Off => -1 };
    let g = |x: &pe::Ff| match x { pe::Ff::N(f) => *f };
    println!("{} {} {} {} {} {}", sol::rf_get(&r), r.s.as_str(), v(&rv.v), g(&rv.f), v(&rw.v), g(&rw.f));
}
