fn main() {
    let e = Some(sol::E::V(sol::C { x: true }, "abc".to_string()));
    let f = Some(sol::E::V(sol::C { x: false }, "ab".to_string()));
    println!("{} {} {} {}", sol::opt_e(&None), sol::opt_e(&Some(sol::E::N)), sol::opt_e(&e), sol::opt_e(&f));
    println!("{} {} {} {}", sol::opt_g(None), sol::opt_g(Some(sol::G::N)), sol::opt_g(Some(sol::G::W(None))), sol::opt_g(Some(sol::G::W(Some(77)))));
    println!("{} {}", sol::req(&e, 5), sol::req(&None, 6));
    let r = sol::rf_make(1.25);
    let rv = sol::rv_make(4);
    let rw = sol::rv_make(0);
    let v = |x: &sol::Vv| match x { sol::Vv::On(n) => *n, sol::Vv::Off => -1 };
    let g = |x: &sol::Ff| match x { sol::Ff::N(f) => *f };
    println!("{} {} {} {} {} {}", sol::rf_get(&r), r.s, v(&rv.v), g(&rv.f), v(&rw.v), g(&rw.f));
}
