// Raw C calls: valid bytes give the body's answer; the byte 2 stops the process (exit 101) before the body
extern "C" { fn fbool__pruv_abi_mix(x: f64, a: *const u8, n: i64) -> i64; }
fn main() {
    let ok = [0u8, 1];
    let off = [1u8, 0];
    unsafe {
        println!("{} {}", fbool__pruv_abi_mix(1.5, ok.as_ptr(), 2), fbool__pruv_abi_mix(1.5, off.as_ptr(), 2));
        let bad = [0u8, 2];
        println!("{}", fbool__pruv_abi_mix(1.5, bad.as_ptr(), 2));
    }
}
