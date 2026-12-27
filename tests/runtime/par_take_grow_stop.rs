fn main() {
    // Full vectors, with a live block behind each, so the growth moves them.
    let a = vec![1u8; 4096];
    let gap = vec![0u8; 4096];
    let b = vec![2u8; 4096];
    let tail = vec![0u8; 4096];
    std::hint::black_box((&gap, &tail));
    sol::run(a, b, 5);
}
