fn main() {
    let mut gate = sol::new_gate();
    println!("{} {}", gate.n, gate.open);
    sol::reset(&mut gate);
    println!("{} {}", gate.n, gate.open);
}
