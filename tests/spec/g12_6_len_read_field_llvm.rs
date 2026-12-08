use sol::pruv_elements::{Engine, Hold};
use sol::pruv_owned::PruvOwned;
fn main() {
    let h = |e: Engine, n: usize| {
        let mut runs = PruvOwned::<u64>::with_capacity(n);
        for _ in 0..n { runs.push(0); }
        Hold { session: PruvOwned::<u8>::from_slice(b"s"), engine: e, runs }
    };
    let mut v = PruvOwned::<Hold>::with_capacity(3);
    v.push(h(Engine::A, 2));
    v.push(h(Engine::B, 5));
    v.push(h(Engine::A, 3));
    println!("{}", sol::terminals(&v, sol::Engine::A));
}
