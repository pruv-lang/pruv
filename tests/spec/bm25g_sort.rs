fn main() {
    for n in [1, 2, 20, 21, 22, 1024, 4097] {
        assert!(sol::run(n), "sort of length {n}");
    }
    println!("true");
}
