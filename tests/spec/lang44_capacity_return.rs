fn main() {
    for n in [0, 4] {
        let v = sol::make(n);
        assert!(v.is_empty());
        assert!(v.capacity() >= n);
    }
    println!("ok");
}
