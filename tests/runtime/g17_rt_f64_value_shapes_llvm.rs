use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver (element layout); g17_rt_f64_value_shapes.rs is hand Rust. `word` keeps its word ABI.
fn main() {
    let show = |a: &pe::ArgVal| match a { pe::ArgVal::Num(n) => format!("num{}", n), pe::ArgVal::Null => "null".to_string() };
    let m = |x: &pe::Mix| match x { pe::Mix::I(i) => format!("i{}", i), pe::Mix::F(f) => format!("f{}", f) };
    let a = pe::Arg { key: PruvText::from("ab"), v: pe::ArgVal::Num(2.5) };
    let b = pe::Arg { key: PruvText::from("c"), v: pe::ArgVal::Null };
    println!("{} {} {} {} {} {}", show(&sol::num(1.5)), show(&sol::num(0.0)), m(&sol::mix(3)), m(&sol::mix(-1)), sol::arg(&a), sol::arg(&b));
    let mut v = PruvOwned::with_capacity(2);
    v.push(a);
    v.push(b);
    println!("{} {}", sol::is_num(&pe::ArgVal::Num(0.5)), sol::nums(&v));
    let d = sol::deep(2.25);
    let o = sol::own(5);
    let w = sol::word();
    let wv = match w.v { sol::V::On(n) => n, sol::V::Off => -1 };
    let text = match &d.text { pe::PruvOption::Some(t) => t.as_str().to_string(), pe::PruvOption::None => "-".to_string() };
    println!("{} {} {} {} {} {} {} {} {}", d.m.l.x, text, sol::deep_x(&d), o.m.l.t.as_str(), o.m.l.x, sol::own_v(&o), w.key, w.e.n, wv);
}
