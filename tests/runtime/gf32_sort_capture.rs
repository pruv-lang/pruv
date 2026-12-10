
fn main() {
    for n in [0, 1, 2, 3, 16, 20, 21, 33, 100, 257, 1025, 4097] {
        for m in [1, 3, 1000] {
            assert!(sol::ctx_order(n, m, false), "ctx_order {n} {m}");
            assert!(sol::ctx_order(n, m, true), "ctx_order flip {n} {m}");
        }
        assert!(sol::near_order(n, 50), "near_order {n}");
        assert!(sol::pin_order(n), "pin_order {n}");
        assert!(sol::weight_order(n), "weight_order {n}");
    }
    println!("true");
}
