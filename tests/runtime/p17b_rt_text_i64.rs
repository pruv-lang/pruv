fn main() {
    // first key overwritten to 1000, len(m) == n, the bool map finds k, "zz" is absent
    for (k, n) in [("한", 300i64), ("", 9), ("codex", 1), ("ab", 8)] {
        let want = 1000 * 100000 + n * 100 + 10;
        assert_eq!(sol::probe(std::hint::black_box(k), n), want, "{k} {n}");
    }
    println!("text key map ok");
}
