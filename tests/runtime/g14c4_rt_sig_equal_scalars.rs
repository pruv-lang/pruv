fn main() {
    let p = sol::step(sol::P { x: 1, y: 2, on: false }, sol::Dir::Up, 5);
    let q = sol::step(p, sol::Dir::Down, 3);
    println!("{} {} {} {}", q.x, q.y, q.on, sol::total(&[1, 2, 3, -4]));
}
