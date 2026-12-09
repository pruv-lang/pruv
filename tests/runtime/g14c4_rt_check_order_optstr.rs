// Raw C calls: valid arguments run the body; bad UTF-8 in `s` with a negative Some length for `t` reports the length
extern "C" { fn pruv_abi_f(s: *const u8, sn: i64, tt: i64, t: *const u8, tn: i64) -> i64; }
fn main() {
    let ok = b"ab";
    let bad = [0xFFu8];
    unsafe {
        println!("{}", pruv_abi_f(ok.as_ptr(), 2, 1, ok.as_ptr(), 1));
        println!("{}", pruv_abi_f(bad.as_ptr(), 1, 1, ok.as_ptr(), -1));
    }
}
