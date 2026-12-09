use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: Vec element records in the native layout (`PruvOption<f64>` tag + slot, `Val::Num(f64)` payload,
// `PruvOwned<W>` of 8-byte f64 records); g16_rt_f64_elements.rs is hand Rust.
fn main() {
    let t = PruvText::from;
    let mut fonts = PruvOwned::with_capacity(1);
    fonts.push(t("f"));
    let mut patch = PruvOwned::with_capacity(3);
    patch.push(pe::Entry { key: t("a"), text: pe::PruvOption::Some(t("t")), num: pe::PruvOption::Some(1.5), fonts });
    patch.push(pe::Entry { key: t("b"), text: pe::PruvOption::None, num: pe::PruvOption::None, fonts: PruvOwned::with_capacity(0) });
    patch.push(pe::Entry { key: t("c"), text: pe::PruvOption::None, num: pe::PruvOption::Some(-0.25), fonts: PruvOwned::with_capacity(0) });
    let mut args = PruvOwned::with_capacity(4);
    args.push(pe::Arg { key: t("x"), value: pe::Val::Num(2.0) });
    args.push(pe::Arg { key: t("y"), value: pe::Val::Text(t("q")) });
    args.push(pe::Arg { key: t("z"), value: pe::Val::Num(-3.5) });
    args.push(pe::Arg { key: t("w"), value: pe::Val::Flag(true) });
    let o = sol::arg_nums(&args);
    let o = o.as_slice();
    let n = |v: &pe::Val| match v { pe::Val::Num(x) => *x, _ => f64::NAN };
    let ws = |xs: &[f64]| { let mut v = PruvOwned::with_capacity(xs.len()); for x in xs { v.push(pe::W { used: *x }); } v };
    let mut cs = PruvOwned::with_capacity(3);
    cs.push(pe::C { name: t("p"), ws: ws(&[0.5, 7.25]) });
    cs.push(pe::C { name: t("q"), ws: ws(&[]) });
    cs.push(pe::C { name: t("r"), ws: ws(&[3.0]) });
    println!("{} {} {} {} {} {} {}", sol::num_sum(&patch), o.len(), o[0].key.as_str(), n(&o[0].value), o[1].key.as_str(), n(&o[1].value), sol::max_used(&cs));
}
