use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver (element layout until GAPFIX-14c stage A); g15_rt_vec_nested_shapes.rs is hand Rust.
fn main() {
    let p = |id: &str, key: &str, note: Option<&str>| pe::Peer { id: PruvText::from(id), actor: pe::Actor { key: PruvText::from(key), note: match note { Some(t) => pe::PruvOption::Some(PruvText::from(t)), None => pe::PruvOption::None } } };
    let mut a = PruvOwned::with_capacity(1);
    a.push(p("a", "k0", None));
    let mut b = PruvOwned::with_capacity(3);
    b.push(p("b1", "k1", Some("\u{e9}")));
    b.push(p("b2", "k2", None));
    b.push(p("b3", "k3", Some("xyz")));
    let n = sol::notes(&a, &b);
    let k = sol::keep(b);
    let s = k.as_slice();
    println!("{} {} {} {} {:?}", n, s.len(), s[1].id.as_str(), s[2].actor.key.as_str(), match &s[0].actor.note { pe::PruvOption::Some(t) => Some(t.as_str()), pe::PruvOption::None => None });
}
