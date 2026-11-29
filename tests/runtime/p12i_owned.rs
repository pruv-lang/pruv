use p12h_count::live;

fn main() {
    // Exclude one-time runtime initialization from the allocation deltas. On LLVM, runtime.c parks freed blocks of
    // up to 1 KiB (PRUV_FC_SLOTS = 4 per size class) instead of releasing them, so warm the cache past 4 frees.
    for _ in 0..5 {
        sol::discard_numbers();
        sol::discard_text();
    }
    let before = live();
    sol::discard_numbers();
    let after_drop_vec = live();
    sol::discard_text();
    let after_drop = live();
    assert_eq!(sol::grow_numbers().as_slice(), &[2, 7]);
    let after_vec = live();
    assert_eq!(sol::grow_text().len(), 3);
    let after_string = live();

    let deltas = (
        after_drop_vec - before,
        after_drop - after_drop_vec,
        after_vec - after_drop,
        after_string - after_vec,
    );
    assert_eq!(deltas, (0, 0, 0, 0));
}
