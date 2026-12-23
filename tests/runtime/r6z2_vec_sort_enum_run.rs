fn main() {
    for n in [0, 1, 2, 20, 21, 33, 100, 600] {
        assert!(sol::run(n), "run {n}");
    }
    println!("true");
}
