// The host names the module types by their module paths; the mangled names still work. The glob import does not
// hide the crates core and g6_adapter, whose same-named modules stay under pruv_paths. The crate pruv_ident_ref does
// not keep r#ref from the root.
use sol::*;

fn show(k: catalog::Kind) -> i64 {
    match k {
        catalog::Kind::Empty => -1,
        catalog::Kind::Some(v) => v,
    }
}

fn main() {
    let p: sol::catalog::Import = sol::make(3);
    let q: sol::a::inner::Import = sol::inner(4);
    let r: sol::Import = sol::Import { n: 5 };
    println!("{}", p.x);
    println!("{}", q.y);
    println!("{}", show(sol::kind(0)));
    println!("{}", show(sol::kind(7)));
    println!("{}", sol::total(p, q, r));
    let old: sol::pruv_m_t_2_7_catalog_6_Import = sol::pruv_paths::catalog::Import { x: 2 };
    println!("{}", old.x);
    let spare: catalog::Spare = catalog::Spare { s: 6 };
    let pin: sol::r#ref::Pin = sol::pin(8);
    let cell: sol::pruv_paths::core::Cell = sol::cell(9);
    let wrapped: sol::pruv_paths::g6_adapter::Wrapped = sol::adapted(10);
    println!("{}", core::cmp::max(spare.s, pin.p));
    core::assert!(cell.c == 9);
    println!("{}", cell.c + wrapped.w);
    println!("{}", g6_adapter::is_even(wrapped.w));
}
