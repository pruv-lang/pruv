use sol::{Engine, Hold};
fn main() {
    let h = |e: Engine, n: usize| Hold { session: "s".to_string(), engine: e, runs: vec![0; n] };
    println!("{}", sol::terminals(&vec![h(Engine::A, 2), h(Engine::B, 5), h(Engine::A, 3)], Engine::A));
}
