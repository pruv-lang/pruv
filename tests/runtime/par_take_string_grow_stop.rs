fn main() {
    // Full strings, with a live block behind each, so the growth moves them.
    let a = "a".repeat(4096);
    let gap = vec![0u8; 4096];
    let b = "b".repeat(4096);
    let tail = vec![0u8; 4096];
    std::hint::black_box((&gap, &tail));
    sol::run(a.into(), b.into(), 5);
}
