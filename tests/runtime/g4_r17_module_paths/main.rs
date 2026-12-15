// The host names the module types by their module paths; the mangled names still work
fn show(k: sol::catalog::Kind) -> i64 {
    match k {
        sol::catalog::Kind::Empty => -1,
        sol::catalog::Kind::Some(v) => v,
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
    let old: sol::pruv_m_t_2_7_catalog_6_Import = sol::catalog::Import { x: 2 };
    println!("{}", old.x);
}
