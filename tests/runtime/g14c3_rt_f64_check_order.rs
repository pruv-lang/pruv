// Raw C calls: valid arguments run the body; a bad byte in `a` together with a bad length of `b` reports the length
extern "C" { fn ford__pruv_abi_f(x: f64, a: *const u8, an: i64, b: *const u8, bn: i64) -> i64; }
fn main() {
    let good = [1u8, 0];
    let bad = [2u8];
    unsafe {
        println!("{}", ford__pruv_abi_f(1.0, good.as_ptr(), 2, good.as_ptr(), 1));
        println!("{}", ford__pruv_abi_f(0.0, bad.as_ptr(), 1, ::std::ptr::null(), -1));
    }
}
