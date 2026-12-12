extern "C" {
    fn pruv_abi_echo(i: *const i64, out: *mut i64);
    fn pruv_abi_wrapped(w: *const i64) -> i64;
}
fn main() {
    assert_eq!(unsafe { pruv_abi_wrapped([0, 257].as_ptr()) }, 0);
    assert_eq!(unsafe { pruv_abi_wrapped([1, 2].as_ptr()) }, 1);
    let mut out = [0; 4];
    for tag in 0..3 {
        let words = [tag, -1, 1, 2 - tag];
        unsafe { pruv_abi_echo(words.as_ptr(), out.as_mut_ptr()); }
        assert_eq!(out, words);
    }
    unsafe { pruv_abi_echo([2, 5, 0, -1].as_ptr(), out.as_mut_ptr()); }
    assert_eq!(out, [2, 5, 0, 0]);
    // The raw word ABI reads any nonzero presence word as Some.
    unsafe { pruv_abi_echo([1, 5, 2, 2].as_ptr(), out.as_mut_ptr()); }
    assert_eq!(out, [1, 5, 1, 2]);
    unsafe { pruv_abi_echo([256, 0, 0, 0].as_ptr(), out.as_mut_ptr()); }
}
