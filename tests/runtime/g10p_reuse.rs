// Exercise the same host hooks as the external-string wrapper, without Node.
include!("@GEN@");

fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    let capture = |n: usize, cap: usize| {
        let args = vec!["ascii".to_owned(), "0".to_owned(), n.to_string()];
        let text = output(&child, &args, cap as i64).unwrap();
        assert_eq!(text.len(), n);
        assert!(text.bytes().all(|b| b == b'x'));
        text
    };
    let scope = pruv_impl::pruv_proc_output::enter();
    // Smaller caps should not trigger a speculative full reservation.
    assert_eq!(capture(272 * 1024, 1 << 20).capacity(), 512 * 1024);
    assert_eq!(capture(528 * 1024, 1536 * 1024).capacity(), 1 << 20);
    let cap = 768 * 1024 + 1;
    let first = capture(cap, cap);
    let recycle = scope.recycler(&first).unwrap();
    let address = first.as_ptr() as usize;
    recycle(first.into_bytes());

    // An unmatched request must leave the slot intact. Keep this result live.
    let other = capture(512 * 1024, 512 * 1024);
    assert_ne!(other.as_ptr() as usize, address);
    // Cross the reuse threshold before the full-reserve threshold. Plain
    // growth would give 256 KiB even if the allocator reused the address.
    let next = capture(128 * 1024 + 1, cap);
    assert_eq!(next.capacity(), cap);
    assert_eq!(next.as_ptr() as usize, address);
    assert!(scope.recycler(&next).is_some());
    assert_eq!(other.len(), 512 * 1024);

    // Same capacity as the preceding result, but a different decoded limit.
    let full = capture(2 << 20, 2 << 20);
    assert!(scope.recycler(&full).is_some());
    drop(full);
    let partial = capture(1536 * 1024, 4 << 20);
    assert_eq!(partial.capacity(), 2 << 20);
    assert!(scope.recycler(&partial).is_none());
}
