fn main() {
    let v = sol::g(vec![1.5, 2.5], sol::S { on: true, n: 3 });
    println!("{} {}", v.len(), v[1]);
}
