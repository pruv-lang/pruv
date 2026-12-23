fn main() {
    for n in [0, 4] {
        let v = sol::make(n);
        assert!(v.is_empty());
        assert!(v.capacity() >= n);
    }
    for n in [0, 1, 7, 8, 9, 128] {
        assert!(sol::has_text("key", n));
        assert!(sol::has_number(-17, n));
    }
    println!("ok");
}
