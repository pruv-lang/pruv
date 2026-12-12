extern "C" { fn pruv_abi_echo(i: *const i64, out: *mut i64); }
fn main() {
    let mut out = [0; 4];
    for tag in 0..3 {
        let words = [tag, -1, 1, 2 - tag];
        unsafe { pruv_abi_echo(words.as_ptr(), out.as_mut_ptr()); }
        assert_eq!(out, words);
    }
    unsafe { pruv_abi_echo([2, 5, 0, -1].as_ptr(), out.as_mut_ptr()); }
    assert_eq!(out, [2, 5, 0, 0]);
    unsafe { pruv_abi_echo([256, 0, 0, 0].as_ptr(), out.as_mut_ptr()); }
}
