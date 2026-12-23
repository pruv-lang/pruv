fn main() {
    println!("{}", sol::run(std::hint::black_box(0)));
    let p = sol::P { n: 5 };
    let f = sol::F { x: 2.5 };
    println!("{} {}", sol::read(&p), sol::read_f(&f));
}
