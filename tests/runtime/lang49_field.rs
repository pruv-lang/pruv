fn main() {
    let r = sol::R { id: "owner".into(), xs: vec![sol::S::N, sol::S::T("value".into()), sol::S::B] };
    assert_eq!(sol::f(&r), r.xs.len() as i64);
    assert!(matches!(&r.xs[1], sol::S::T(t) if t == "value"));
}
