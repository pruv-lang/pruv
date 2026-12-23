fn main() {
    let g = sol::mk();
    let before = sol::sizes(&g);
    let g = sol::grow(g);
    println!("{} {}", before, sol::sizes(&g));
}
