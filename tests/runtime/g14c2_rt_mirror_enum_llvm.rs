use sol::pruv_elements as pe;
use sol::pruv_owned::PruvOwned;

// LLVM host driver: the mirror enum is copied, cloned and compared like the hand enum (LLVMSLOW-C5)
fn main() {
    let m = pe::Mode::Plan;
    let copied = m;
    let cloned = copied.clone();
    let mut v = PruvOwned::with_capacity(1);
    v.push(pe::Opt { mode: cloned, n: 3 });
    println!("{} {}", sol::positive(&v), m == pe::Mode::Plan && m != pe::Mode::Normal);
}
