fn main() {
    for n in [0, 1, 2, 3, 15, 16, 17, 20, 21, 31, 32, 33, 47, 64, 100, 129, 255, 256, 257, 300, 511, 512, 513, 1000, 1024, 1025, 1026, 4097] {
        for m in [1, 2, 3, 7, 1000] {
            assert!(sol::keyed_items(n, m), "keyed_items {n} {m}");
            assert!(sol::desc_items(n, m), "desc_items {n} {m}");
            assert!(sol::keyed_tags(n, m), "keyed_tags {n} {m}");
        }
        for shape in 0..3 {
            assert!(sol::ints(n, shape), "ints {n} {shape}");
        }
        assert!(sol::bools(n), "bools {n}");
    }
    println!("true");
}
