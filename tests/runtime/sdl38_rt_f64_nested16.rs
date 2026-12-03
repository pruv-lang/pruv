macro_rules! w { ($t:ident, $i:expr, $n:expr) => { sol::$t { b: $n % 2 == 0, inner: $i, y: $n as f64 + 0.5 } } }
fn build(x: f64) -> sol::R15 {
    let r0 = sol::R0 { a: true, x, k: 11 };
    let r1 = w!(R1, r0, 1); let r2 = w!(R2, r1, 2); let r3 = w!(R3, r2, 3); let r4 = w!(R4, r3, 4);
    let r5 = w!(R5, r4, 5); let r6 = w!(R6, r5, 6); let r7 = w!(R7, r6, 7); let r8 = w!(R8, r7, 8);
    let r9 = w!(R9, r8, 9); let r10 = w!(R10, r9, 10); let r11 = w!(R11, r10, 11); let r12 = w!(R12, r11, 12);
    let r13 = w!(R13, r12, 13); let r14 = w!(R14, r13, 14); w!(R15, r14, 15)
}
fn main() {
    for bits in [0x8000_0000_0000_0000u64, 0x7ff8_0000_0000_4321] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::deep_x(build(x)).to_bits(), bits);
        assert_eq!(sol::mid_y(build(x)), 8.5);
        let mut r = build(1.0);
        sol::set_deep(&mut r, x);
        assert_eq!(r.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.inner.x.to_bits(), bits);
        assert!(r.b && r.inner.b && r.y == 15.5 && r.inner.inner.inner.inner.inner.inner.inner.y == 8.5);
        assert_eq!(sol::via_map(build(x), true).to_bits(), bits);
        assert_eq!(sol::via_map(build(x), false), 7.0);
    }
    println!("ok");
}
