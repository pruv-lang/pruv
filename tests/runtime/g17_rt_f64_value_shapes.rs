// Hand Rust driver (rs/rust); g17_rt_f64_value_shapes_llvm.rs is the native-layout driver.
fn main() {
    let show = |a: &sol::ArgVal| match a { sol::ArgVal::Num(n) => format!("num{}", n), sol::ArgVal::Null => "null".to_string() };
    let m = |x: &sol::Mix| match x { sol::Mix::I(i) => format!("i{}", i), sol::Mix::F(f) => format!("f{}", f) };
    let a = sol::Arg { key: "ab".to_string(), v: sol::ArgVal::Num(2.5) };
    let b = sol::Arg { key: "c".to_string(), v: sol::ArgVal::Null };
    println!("{} {} {} {} {} {}", show(&sol::num(1.5)), show(&sol::num(0.0)), m(&sol::mix(3)), m(&sol::mix(-1)), sol::arg(&a), sol::arg(&b));
    println!("{} {}", sol::is_num(sol::ArgVal::Num(0.5)), sol::nums(&vec![a, b]));
    let d = sol::deep(2.25);
    let o = sol::own(5);
    let w = sol::word();
    let v = match w.v { sol::V::On(n) => n, sol::V::Off => -1 };
    println!("{} {} {} {} {} {} {} {} {}", d.m.l.x, d.text.as_deref().unwrap_or("-"), sol::deep_x(&d), o.m.l.t, o.m.l.x, sol::own_v(&o), w.key, w.e.n, v);
}
