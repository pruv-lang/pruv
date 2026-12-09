use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: the --rust-bindings wrapper takes records in the native layout (`pruv_elements`, f64 slots
// 8-byte aligned, `PruvOption<f64>` tag + slot); g16_rt_f64_records.rs is hand Rust.
fn main() {
    let mut gpus = PruvOwned::with_capacity(3);
    gpus.push(pe::Gpu { name: PruvText::from("a"), busy: pe::PruvOption::Some(0.5) });
    gpus.push(pe::Gpu { name: PruvText::from("b"), busy: pe::PruvOption::None });
    gpus.push(pe::Gpu { name: PruvText::from("c"), busy: pe::PruvOption::Some(0.75) });
    let s = pe::Summary { cpu: pe::PruvOption::Some(0.25), mem: pe::Mem { used: 1.0, total: 4.0 }, label: PruvText::from("box"), gpus };
    let p = sol::summarize(&s);
    let gpu = match p.gpu { pe::PruvOption::Some(g) => Some(g), pe::PruvOption::None => None };
    let c = |k: i64| match sol::coerce(k) {
        pe::Coerced::Num(n) => format!("num {}", n),
        pe::Coerced::Text(t) => format!("text {}", t.as_str()),
        pe::Coerced::Keep => String::from("keep"),
    };
    let mut ws = PruvOwned::with_capacity(2);
    ws.push(pe::W { id: 7, used: 3.0 });
    ws.push(pe::W { id: 9, used: -0.5 });
    let h = sol::halve(&ws);
    let h = h.as_slice();
    println!("{} {} {:?} {} | {} | {} | {} | {} {} {} {}", p.label.as_str(), p.cpu, gpu, p.n, c(0), c(1), c(2),
        h[0].id, h[0].used, h[1].id, h[1].used);
    let t = sol::tagged(1.25);
    let tg = match t.gpu { pe::PruvOption::Some(g) => Some(g), pe::PruvOption::None => None };
    let r = |a, b| match sol::ratio(a, b) { pe::PruvOption::Some(x) => Some(x), pe::PruvOption::None => None };
    println!("{:?} {:?} {} {} {} {} {:?}", r(1, 4), r(1, 0), sol::or_zero(&pe::PruvOption::Some(1.5)), sol::or_zero(&pe::PruvOption::None),
        sol::mem_ratio(&s), t.label.as_str(), (t.cpu, tg, t.n));
}
