// C calls of pruv_abi_f: "ab" runs the body; the byte 0xFF is not UTF-8 and stops before the body (exit 101)
extern "C" { fn pruv_abi_f(x: f64, s: *const u8, n: i64) -> i64; }
fn main() {
    let good = b"ab";
    let bad = [0xFFu8];
    unsafe {
        println!("{}", pruv_abi_f(1.0, good.as_ptr(), 2));
        println!("{}", pruv_abi_f(1.0, bad.as_ptr(), 1));
    }
}
