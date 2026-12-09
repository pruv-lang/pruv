// GAPFIX-18 audit (piece A #4): the raw C entry of an enum whose payload holds `x: Option<B>` (B fieldless) checks
// the inner option flag byte and the active B tag word like the outer tag. Layout: tag word, String { ptr, len, cap },
// { i1 flag, B tag word } (48 bytes). A valid value runs; a bad inner flag stops with `invalid representation`.
extern "C" { fn pruv_abi_f(e: *const u8) -> i64; }
fn call(bytes: &[u64; 6]) -> i64 { unsafe { pruv_abi_f(bytes.as_ptr() as *const u8) } }
fn main() {
    let _ = sol::f;
    let mut v = [1u64, 0, 0, 0, 1, 1];
    println!("{}", call(&v));
    v[4] = 0;
    println!("{}", call(&v));
    let mut bad = [1u64, 0, 0, 0, 1, 1];
    unsafe { *(bad.as_mut_ptr() as *mut u8).add(32) = 2; }
    println!("{}", call(&bad));
}
